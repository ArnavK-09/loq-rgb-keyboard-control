use wmi::{Variant, WMIConnection};

const WMI_SCOPE: &str = "ROOT\\WMI";
const GAMEZONE_CLASS: &str = "LENOVO_GAMEZONE_DATA";
const OWNER_METHOD: &str = "SetLightControlOwner";

pub fn take_ownership() -> Result<(), String> {
    let connection =
        WMIConnection::with_namespace_path(WMI_SCOPE).map_err(|error| error.to_string())?;
    let mut instances = connection
        .exec_query(format!("SELECT * FROM {GAMEZONE_CLASS}"))
        .map_err(|error| error.to_string())?;
    let instance = instances
        .next()
        .transpose()
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("{GAMEZONE_CLASS} is not available"))?;
    let path = instance.path().map_err(|error| error.to_string())?;

    let input = connection
        .get_object(GAMEZONE_CLASS)
        .map_err(|error| error.to_string())?
        .get_method(OWNER_METHOD)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("{OWNER_METHOD} is not available"))?
        .spawn_instance()
        .map_err(|error| error.to_string())?;
    input
        .put_property("Data", Variant::UI4(1))
        .map_err(|error| error.to_string())?;
    connection
        .exec_method(path, OWNER_METHOD, Some(&input))
        .map_err(|error| error.to_string())?;
    Ok(())
}
