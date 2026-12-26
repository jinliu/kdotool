use dbus::Error;
use dbus::blocking::{Connection, Proxy, stdintf::org_freedesktop_dbus::Introspectable};

const INTERFACE: &str = "org.kde.kwin.Scripting";

/// Loads a script and returns its ID, or a negative number if the name is already taken.
///
/// KWin uses the number of loaded scripts as the next ID. Once a script has been unloaded, that
/// ID may still belong to another one: <https://bugs.kde.org/show_bug.cgi?id=530627>. The new
/// script is then unreachable, and `run` or `stop` would go to the other script.
pub fn load_script(proxy: &Proxy<&Connection>, path: &str, name: &str) -> Result<i32, Error> {
    let used_ids = script_ids(&proxy.introspect()?);
    let mut placeholders = Vec::new();
    let id = loop {
        let id = load(proxy, path, name)?;
        if !used_ids.contains(&id) {
            break id;
        }
        // Load it again after a placeholder, which is never run, to get the next ID.
        unload(proxy, name)?;
        let placeholder = format!("{name}-placeholder-{}", placeholders.len());
        load(proxy, path, &placeholder)?;
        placeholders.push(placeholder);
    };
    for placeholder in &placeholders {
        unload(proxy, placeholder)?;
    }
    Ok(id)
}

fn load(proxy: &Proxy<&Connection>, path: &str, name: &str) -> Result<i32, Error> {
    let (id,) = proxy.method_call(INTERFACE, "loadScript", (path, name))?;
    Ok(id)
}

fn unload(proxy: &Proxy<&Connection>, name: &str) -> Result<(), Error> {
    proxy.method_call(INTERFACE, "unloadScript", (name,))
}

/// Extracts the IDs from the `<node name="Script0"/>` children of `/Scripting`.
fn script_ids(introspection: &str) -> Vec<i32> {
    introspection
        .split("<node name=\"Script")
        .skip(1)
        .filter_map(|rest| rest.split('"').next()?.parse().ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_script_ids() {
        let xml = r#"<node>
  <interface name="org.kde.kwin.Scripting"><method name="start"/></interface>
  <node name="Script0"/>
  <node name="Script12"/>
</node>"#;
        assert_eq!(script_ids(xml), [0, 12]);
        assert!(script_ids("<node></node>").is_empty());
    }
}
