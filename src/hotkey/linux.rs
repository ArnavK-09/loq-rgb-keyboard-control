use std::{fs, io, mem, os::fd::RawFd, sync::mpsc::Sender, thread};

use super::HotkeyEvent;

const GENL_ID_CTRL: u16 = 0x10;
const CTRL_CMD_GETFAMILY: u8 = 3;
const CTRL_ATTR_FAMILY_ID: u16 = 1;
const CTRL_ATTR_FAMILY_NAME: u16 = 2;
const CTRL_ATTR_MCAST_GROUPS: u16 = 7;
const CTRL_ATTR_MCAST_GRP_NAME: u16 = 1;
const CTRL_ATTR_MCAST_GRP_ID: u16 = 2;

const NLM_F_REQUEST: u16 = 1;
const NLMSG_ERROR: u16 = 2;
const NLMSG_HEADER_BYTES: usize = 16;
const GENL_HEADER_BYTES: usize = 4;
const ATTR_HEADER_BYTES: usize = 4;
const NLA_TYPE_MASK: u16 = 0x3fff;

const ACPI_FAMILY_NAME: &str = "acpi_event";
const ACPI_MCAST_GROUP_NAME: &str = "acpi_mc_group";
const ACPI_GENL_CMD_EVENT: u8 = 1;
const ACPI_GENL_ATTR_EVENT: u16 = 1;

const DEVICE_CLASS_BYTES: usize = 20;
const BUS_ID_BYTES: usize = 15;
const EVENT_TYPE_OFFSET: usize = DEVICE_CLASS_BYTES + BUS_ID_BYTES + 1;
const WMI_DEVICE_CLASS: &[u8] = b"wmi";
const WMI_BUS_ID_PREFIX: &[u8] = b"PNP0C14";
const LIGHT_PROFILE_GUID: &str = "D320289E-8FEA-41E0-86F9-811D83151B5F";
const LIGHT_PROFILE_FALLBACK_TYPES: [u32; 3] = [0x00d8, 0x00e6, 0xe600];
const RECV_BUFFER_BYTES: usize = 8192;

pub fn spawn(tx: Sender<HotkeyEvent>) {
    thread::spawn(move || {
        if let Err(error) = listen(&tx) {
            let _ = tx.send(HotkeyEvent::Unavailable(error));
        }
    });
}

fn listen(tx: &Sender<HotkeyEvent>) -> Result<(), String> {
    let socket = NetlinkSocket::open()?;
    let family = resolve_family(&socket)?;
    socket.join_group(family.group_id)?;
    let light_profile_types = light_profile_event_types();
    if tx.send(HotkeyEvent::Ready).is_err() {
        return Ok(());
    }

    let mut buffer = vec![0u8; RECV_BUFFER_BYTES];
    loop {
        let received = match socket.recv(&mut buffer) {
            Ok(received) => received,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(format!("ACPI event socket read failed: {error}")),
        };
        for event in acpi_events(&buffer[..received], family.id) {
            if is_light_profile_event(&event, &light_profile_types)
                && tx.send(HotkeyEvent::LightProfileChanged).is_err()
            {
                return Ok(());
            }
        }
    }
}

struct AcpiFamily {
    id: u16,
    group_id: u32,
}

fn resolve_family(socket: &NetlinkSocket) -> Result<AcpiFamily, String> {
    socket.send_to_kernel(&family_query())?;
    let mut buffer = vec![0u8; RECV_BUFFER_BYTES];
    let received = socket
        .recv(&mut buffer)
        .map_err(|error| format!("ACPI event family lookup failed: {error}"))?;
    parse_family_reply(&buffer[..received])
        .ok_or_else(|| "The kernel does not expose the acpi_event netlink family".to_string())
}

fn family_query() -> Vec<u8> {
    let name = ACPI_FAMILY_NAME.as_bytes();
    let attr_len = ATTR_HEADER_BYTES + name.len() + 1;
    let total_len = NLMSG_HEADER_BYTES + GENL_HEADER_BYTES + align4(attr_len);
    let mut message = vec![0u8; total_len];

    write_u32(&mut message, 0, total_len as u32);
    write_u16(&mut message, 4, GENL_ID_CTRL);
    write_u16(&mut message, 6, NLM_F_REQUEST);
    write_u32(&mut message, 8, 1);
    message[NLMSG_HEADER_BYTES] = CTRL_CMD_GETFAMILY;
    message[NLMSG_HEADER_BYTES + 1] = 1;

    let attr_offset = NLMSG_HEADER_BYTES + GENL_HEADER_BYTES;
    write_u16(&mut message, attr_offset, attr_len as u16);
    write_u16(&mut message, attr_offset + 2, CTRL_ATTR_FAMILY_NAME);
    let name_offset = attr_offset + ATTR_HEADER_BYTES;
    message[name_offset..name_offset + name.len()].copy_from_slice(name);
    message
}

fn parse_family_reply(datagram: &[u8]) -> Option<AcpiFamily> {
    for message in messages(datagram) {
        if message.kind == NLMSG_ERROR || message.kind != GENL_ID_CTRL {
            continue;
        }
        let attributes = message.payload.get(GENL_HEADER_BYTES..)?;
        let mut id = None;
        let mut group_id = None;

        for (kind, payload) in attributes_of(attributes) {
            if kind == CTRL_ATTR_FAMILY_ID {
                id = read_u16(payload, 0);
            } else if kind == CTRL_ATTR_MCAST_GROUPS {
                for (_, group) in attributes_of(payload) {
                    let mut name_matches = false;
                    let mut candidate = None;
                    for (group_kind, group_payload) in attributes_of(group) {
                        if group_kind == CTRL_ATTR_MCAST_GRP_NAME {
                            name_matches =
                                string_field(group_payload) == ACPI_MCAST_GROUP_NAME.as_bytes();
                        } else if group_kind == CTRL_ATTR_MCAST_GRP_ID {
                            candidate = read_u32(group_payload, 0);
                        }
                    }
                    if name_matches {
                        group_id = candidate;
                    }
                }
            }
        }

        if let (Some(id), Some(group_id)) = (id, group_id) {
            return Some(AcpiFamily { id, group_id });
        }
    }
    None
}

struct AcpiEvent<'a> {
    device_class: &'a [u8],
    bus_id: &'a [u8],
    event_type: u32,
}

fn acpi_events(datagram: &[u8], family_id: u16) -> Vec<AcpiEvent<'_>> {
    let mut events = Vec::new();
    for message in messages(datagram) {
        if message.kind != family_id {
            continue;
        }
        if message.payload.first() != Some(&ACPI_GENL_CMD_EVENT) {
            continue;
        }
        let Some(attributes) = message.payload.get(GENL_HEADER_BYTES..) else {
            continue;
        };
        for (kind, payload) in attributes_of(attributes) {
            if kind != ACPI_GENL_ATTR_EVENT {
                continue;
            }
            let Some(device_class) = payload.get(..DEVICE_CLASS_BYTES) else {
                continue;
            };
            let Some(bus_id) = payload.get(DEVICE_CLASS_BYTES..DEVICE_CLASS_BYTES + BUS_ID_BYTES)
            else {
                continue;
            };
            let Some(event_type) = read_u32(payload, EVENT_TYPE_OFFSET) else {
                continue;
            };
            events.push(AcpiEvent {
                device_class: string_field(device_class),
                bus_id: string_field(bus_id),
                event_type,
            });
        }
    }
    events
}

fn is_light_profile_event(event: &AcpiEvent<'_>, event_types: &[u32]) -> bool {
    event.device_class == WMI_DEVICE_CLASS
        && event.bus_id.starts_with(WMI_BUS_ID_PREFIX)
        && event_types.contains(&event.event_type)
}

fn light_profile_event_types() -> Vec<u32> {
    let mut types = LIGHT_PROFILE_FALLBACK_TYPES.to_vec();
    if let Ok(entries) = fs::read_dir("/sys/bus/wmi/devices") {
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(guid) = fs::read_to_string(path.join("guid")) else {
                continue;
            };
            if !guid.trim().eq_ignore_ascii_case(LIGHT_PROFILE_GUID) {
                continue;
            }
            let Ok(notify_id) = fs::read_to_string(path.join("notify_id")) else {
                continue;
            };
            if let Ok(value) = u32::from_str_radix(notify_id.trim(), 16) {
                types.push(value);
            }
        }
    }
    types.sort_unstable();
    types.dedup();
    types
}

struct NetlinkMessage<'a> {
    kind: u16,
    payload: &'a [u8],
}

fn messages(datagram: &[u8]) -> Vec<NetlinkMessage<'_>> {
    let mut result = Vec::new();
    let mut offset = 0;
    while let Some(length) = read_u32(datagram, offset) {
        let length = length as usize;
        if length < NLMSG_HEADER_BYTES {
            break;
        }
        let Some(kind) = read_u16(datagram, offset + 4) else {
            break;
        };
        let Some(payload) = datagram.get(offset + NLMSG_HEADER_BYTES..offset + length) else {
            break;
        };
        result.push(NetlinkMessage { kind, payload });
        offset += align4(length);
        if offset >= datagram.len() {
            break;
        }
    }
    result
}

fn attributes_of(bytes: &[u8]) -> Vec<(u16, &[u8])> {
    let mut result = Vec::new();
    let mut offset = 0;
    while let Some(length) = read_u16(bytes, offset) {
        let length = length as usize;
        if length < ATTR_HEADER_BYTES {
            break;
        }
        let Some(kind) = read_u16(bytes, offset + 2) else {
            break;
        };
        let Some(payload) = bytes.get(offset + ATTR_HEADER_BYTES..offset + length) else {
            break;
        };
        result.push((kind & NLA_TYPE_MASK, payload));
        offset += align4(length);
        if offset >= bytes.len() {
            break;
        }
    }
    result
}

fn string_field(bytes: &[u8]) -> &[u8] {
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    &bytes[..end]
}

fn align4(length: usize) -> usize {
    (length + 3) & !3
}

fn read_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    let slice = bytes.get(offset..offset.checked_add(2)?)?;
    let mut value = [0u8; 2];
    value.copy_from_slice(slice);
    Some(u16::from_ne_bytes(value))
}

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset.checked_add(4)?)?;
    let mut value = [0u8; 4];
    value.copy_from_slice(slice);
    Some(u32::from_ne_bytes(value))
}

fn write_u16(bytes: &mut [u8], offset: usize, value: u16) {
    bytes[offset..offset + 2].copy_from_slice(&value.to_ne_bytes());
}

fn write_u32(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_ne_bytes());
}

struct NetlinkSocket {
    fd: RawFd,
}

impl NetlinkSocket {
    fn open() -> Result<Self, String> {
        let fd = unsafe {
            libc::socket(
                libc::AF_NETLINK,
                libc::SOCK_RAW | libc::SOCK_CLOEXEC,
                libc::NETLINK_GENERIC,
            )
        };
        if fd < 0 {
            return Err(format!(
                "Could not open the ACPI event socket: {}",
                io::Error::last_os_error()
            ));
        }
        let socket = Self { fd };
        socket.bind()?;
        Ok(socket)
    }

    fn bind(&self) -> Result<(), String> {
        let mut address: libc::sockaddr_nl = unsafe { mem::zeroed() };
        address.nl_family = libc::AF_NETLINK as libc::sa_family_t;
        let result = unsafe {
            libc::bind(
                self.fd,
                std::ptr::addr_of!(address).cast::<libc::sockaddr>(),
                mem::size_of::<libc::sockaddr_nl>() as libc::socklen_t,
            )
        };
        if result < 0 {
            return Err(format!(
                "Could not bind the ACPI event socket: {}",
                io::Error::last_os_error()
            ));
        }
        Ok(())
    }

    fn send_to_kernel(&self, bytes: &[u8]) -> Result<(), String> {
        let mut destination: libc::sockaddr_nl = unsafe { mem::zeroed() };
        destination.nl_family = libc::AF_NETLINK as libc::sa_family_t;
        let sent = unsafe {
            libc::sendto(
                self.fd,
                bytes.as_ptr().cast(),
                bytes.len(),
                0,
                std::ptr::addr_of!(destination).cast::<libc::sockaddr>(),
                mem::size_of::<libc::sockaddr_nl>() as libc::socklen_t,
            )
        };
        if sent < 0 {
            return Err(format!(
                "Could not query the ACPI event family: {}",
                io::Error::last_os_error()
            ));
        }
        Ok(())
    }

    fn recv(&self, buffer: &mut [u8]) -> io::Result<usize> {
        let received = unsafe { libc::recv(self.fd, buffer.as_mut_ptr().cast(), buffer.len(), 0) };
        if received < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(received as usize)
    }

    fn join_group(&self, group_id: u32) -> Result<(), String> {
        let result = unsafe {
            libc::setsockopt(
                self.fd,
                libc::SOL_NETLINK,
                libc::NETLINK_ADD_MEMBERSHIP,
                std::ptr::addr_of!(group_id).cast(),
                mem::size_of::<u32>() as libc::socklen_t,
            )
        };
        if result < 0 {
            return Err(format!(
                "Could not subscribe to ACPI events: {}",
                io::Error::last_os_error()
            ));
        }
        Ok(())
    }
}

impl Drop for NetlinkSocket {
    fn drop(&mut self) {
        unsafe {
            libc::close(self.fd);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{acpi_events, is_light_profile_event};

    fn notification() -> Vec<u8> {
        let mut bytes = vec![0u8; 68];
        bytes[..4].copy_from_slice(&68u32.to_ne_bytes());
        bytes[4..6].copy_from_slice(&42u16.to_ne_bytes());
        bytes[16] = 1;
        bytes[20..22].copy_from_slice(&48u16.to_ne_bytes());
        bytes[22..24].copy_from_slice(&1u16.to_ne_bytes());
        bytes[24..27].copy_from_slice(b"wmi");
        bytes[44..54].copy_from_slice(b"PNP0C14:04");
        bytes[60..64].copy_from_slice(&0xd8u32.to_ne_bytes());
        bytes[64..68].copy_from_slice(&1u32.to_ne_bytes());
        bytes
    }

    #[test]
    fn recognizes_lighting_notifications_and_filters_unrelated_events() {
        let mut bytes = notification();
        let events = acpi_events(&bytes, 42);
        assert_eq!(events.len(), 1);
        assert!(is_light_profile_event(&events[0], &[0xd8]));
        assert!(!is_light_profile_event(&events[0], &[0xd9]));
        assert!(acpi_events(&bytes, 43).is_empty());
        bytes[24..27].copy_from_slice(b"key");
        assert!(!is_light_profile_event(
            &acpi_events(&bytes, 42)[0],
            &[0xd8]
        ));
        bytes[24..27].copy_from_slice(b"wmi");
        bytes[44..51].copy_from_slice(b"PNP0000");
        assert!(!is_light_profile_event(
            &acpi_events(&bytes, 42)[0],
            &[0xd8]
        ));
    }

    #[test]
    fn ignores_truncated_notifications() {
        let bytes = notification();
        for length in 0..bytes.len() {
            assert!(acpi_events(&bytes[..length], 42).is_empty());
        }
    }
}
