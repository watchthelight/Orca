// <wtl> project: orca | file: crates/ui/tests/icon.rs | author: watchthelight </wtl>
//! The icon table is the Svelte one (apps/desktop/src/ui/Icon.svelte), name for name and
//! outline for outline, while both exist.

use orca_ui::icon::Icon;

#[test]
fn has_the_outlines_of_the_svelte_table() {
    let svelte = include_str!("../../../apps/desktop/src/ui/Icon.svelte");
    let table = &svelte[svelte.find("const shapes = {").expect("the table")..];
    for icon in Icon::ALL {
        let name = icon.name();
        let key =
            if name.contains('-') { format!("\"{name}\": {{") } else { format!("{name}: {{") };
        let at = table.find(&key).unwrap_or_else(|| panic!("{name} is not in the Svelte table"));
        let entry = &table[at..at + table[at..].find("},").expect("the entry ends")];
        let (line, area) = icon.shapes();
        for (kind, outline) in [("line", line), ("area", area)] {
            match outline {
                Some(outline) => assert!(
                    entry.contains(&format!("{kind}: \"{outline}\"")),
                    "{name}: {kind} differs"
                ),
                None => assert!(
                    !entry.contains(&format!("{kind}:")),
                    "{name}: the Svelte table has a {kind}"
                ),
            }
        }
    }
    assert_eq!(table.matches(": {").count() - table.matches("satisfies").count(), Icon::ALL.len());
}
