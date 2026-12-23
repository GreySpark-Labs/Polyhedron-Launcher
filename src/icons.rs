//! Polyhedron's own icons. They look the same on every system, so none of them name an SF Symbol.
//!
//! Each is drawn on a grid of 24 by 24, and meant to be shown at 24 by 24 points unless its
//! comment says otherwise.

use havasu_ui::{Symbol, SymbolView, gpui::px};

macro_rules! icons {
    ($($name:ident = $drawing:literal;)*) => {
        $(pub const $name: Symbol = Symbol::new("", $drawing);)*

        #[cfg(test)]
        const ALL: &[(&str, &str)] = &[$((stringify!($name), $drawing)),*];
    };
}

icons! {
    NEWS = "<g stroke-width='1.5'><path d='M7.3 20.6V6.3a1.9 1.9 0 0 1 1.9-1.9H19a1.9 1.9 0 0 1 1.9 1.9v12.4a1.9 1.9 0 0 1-1.9 1.9H5.2a1.8 1.8 0 0 1-1.8-1.8v-6.5a1.6 1.6 0 0 1 1.6-1.6h2.3'/></g><path stroke-width='1.1' d='M10.2 8.3h7.9M10.2 11.1h7.9M15.1 13.9h3M15.1 16.6h3'/><rect fill='#000' stroke='none' x='9.6' y='13.3' width='4' height='3.9' rx='.8'/>";
    HELP = "<g stroke-width='1.5'><circle cx='12' cy='12' r='8.1'/><path d='M9.8 10.1a2.25 2.25 0 1 1 3.5 1.9c-.8.5-1.3.9-1.3 1.8'/><path stroke-width='1.8' d='M12 16.3v.01'/></g>";
    INFO = "<g stroke-width='1.5'><circle cx='12' cy='12' r='8.1'/><path stroke-width='1.8' d='M12 11.3v4.6M12 8.1v.01'/></g>";
    CHEVRON_DOWN = "<path stroke-width='1.7' d='M9.1 10.7l2.9 2.8 2.9-2.8'/>";
    // For the headers of groups, which have a wider one.
    DISCLOSURE = "<path stroke-width='1.7' d='M7.2 10l4.8 4.6 4.8-4.6'/>";
    DISCLOSURE_CLOSED = "<path stroke-width='1.7' d='M10 7.2l4.6 4.8-4.6 4.8'/>";
    ACCOUNT_CHEVRON = "<path stroke-width='3' d='M9.8 5.6L13.4 12l-3.6 6.4'/>";
    FOLDER = "<path stroke-width='1.5' d='M3.3 6.8a1.75 1.75 0 0 1 1.75-1.75h3.3c.5 0 .95.2 1.3.55l.55.55c.3.3.75.5 1.2.5h7.55a1.75 1.75 0 0 1 1.75 1.75v8.8a1.75 1.75 0 0 1-1.75 1.75H5.05A1.75 1.75 0 0 1 3.3 17.2z'/><path stroke-width='1.1' d='M5.7 9.3h12.6'/>";
    SLIDERS = "<g stroke-width='1.4'><path d='M4.1 6.8h8.7M17.2 6.8h2.8M4.1 12h2.3M10.8 12H20M4.1 17.2h8.7M17.2 17.2h2.8'/><path d='M12.8 6.8l1.1-1.4h2.2l1.1 1.4-1.1 1.4h-2.2zM6.4 12l1.1-1.4h2.2l1.1 1.4-1.1 1.4H7.5zM12.8 17.2l1.1-1.4h2.2l1.1 1.4-1.1 1.4h-2.2z'/></g>";
    UPDATE = "<g stroke-width='1.5'><path d='M9 16H6.4a3.95 3.95 0 0 1-.1-7.9h.4a5.8 5.8 0 0 1 11-.5 4.25 4.25 0 0 1 .3 8.4H15'/><path d='M12 12v9M9 18.2l3 3 3-3'/></g>";
    CAT = "<g stroke-width='1.25'><path d='M7.7 3.6c-1.8-.7-3.9-.7-5.2.6C.9 5.8 1.2 8 2.5 9.1c.4.4.8.6 1.3.7'/><path d='M3.8 14.4c.2-1.4.1-2.8.2-4.6.2-1.1 1.4-1.9 3-1.9 2.7 0 5.4.2 8 .2 1.3 0 1.7-1.5 2.7-2.9l1.4-2.1c.1-.2.3-.2.4 0l.7 1.5c.6.5 1.3.8 1.8 1.4.9 1.1.3 2.1-.7 2.6-.5.2-1 .3-1.6.3.1 1.2 0 2.5-.4 3.3-.6 1.2-2.3 2-2.7 3.5-.2.9-.1 2.2-.1 3.2.8.3 1.2.7 1.1 1.2-.1.6-.6.8-1.3.8h-1.3c-.5 0-.8-.3-.8-.8-.1-1.6.2-3.2-.1-4.7-1.9.3-4.3.3-6.7-.1-.4 1.5-.4 2.7-.4 4.1.8.3 1.2.7 1.1 1.2-.1.5-.6.8-1.3.8H5c-.4 0-.7-.2-.8-.6-.4-1.5-.9-3.2-1.2-4.5-.1-.6.6-1.1.8-1.9z'/><path d='M6.8 15.3c.1-.7.5-1.4.8-2.2M14 15.4c-.1-.7 0-1.5.3-2.2'/></g><circle fill='#000' stroke='none' cx='19.7' cy='6.6' r='.7'/>";
    ADD = "<path stroke-width='1.5' d='M12 3.9l7.1 4.1v8L12 20.1 4.9 16V8z'/><path stroke-width='1.3' d='M12 8.9v6.2M8.9 12h6.2'/>";
    MORE = "<g fill='#000' stroke='none'><circle cx='5.9' cy='12' r='1.7'/><circle cx='12' cy='12' r='1.7'/><circle cx='18.1' cy='12' r='1.7'/></g>";
    PLAY = "<path fill='#000' stroke-width='2' d='M5.4 3.2v17.2L20.6 11.8z'/>";
    // Takes the place of the one above while the game runs.
    STOP = "<rect fill='#000' stroke-width='2' x='5.4' y='5.4' width='13.2' height='13.2' rx='1.6'/>";
    EDIT = "<path stroke-width='1.3' d='M12 3l7.9 4.5v9L12 21l-7.9-4.5v-9z'/><g stroke-width='1'><path d='M7.2 9.3h4.5M15.5 9.3h1.3M7.2 14.3h1.1M12.1 14.3h4.7'/><path d='M11.7 9.3l1-1.2h1.8l1 1.2-1 1.2h-1.8zM8.3 14.3l1-1.2h1.8l1 1.2-1 1.2H9.3z'/></g>";
    // The same folder as above, but larger and with thinner lines, for the sidebar.
    INSTANCE_FOLDER = "<path stroke-width='1.4' d='M1.9 5.8a1.9 1.9 0 0 1 1.9-1.9h3.9c.5 0 1 .2 1.4.6l.7.6c.4.4.8.6 1.4.6h9a1.9 1.9 0 0 1 1.9 1.9v10.6a1.9 1.9 0 0 1-1.9 1.9H3.8a1.9 1.9 0 0 1-1.9-1.9z'/><path stroke-width='1.1' d='M4.5 8.8h15'/>";
    EXPORT = "<g stroke-width='1.3'><path d='M9.2 7.9L5.1 10.2v8.1L12 22l6.9-3.7v-8.1L14.7 7.9'/><path d='M12 14.7V2.2M8.7 5.4L12 2.2l3.3 3.2'/></g>";
    DUPLICATE = "<g stroke-width='1.3'><path d='M13.3 6.3l6.9 4v7.6l-6.9 4-6.9-4v-7.6z'/><path d='M6.3 15L3.6 13.5V5.6l6.7-3.7 6.7 3.7v2.3'/></g>";
    SHORTCUT = "<path stroke-width='1.3' d='M12.7 4.2v4.7C6.3 9 2.8 12.7 2.8 19.7c0 .4.5.5.7.1 1.7-3 4.4-4.5 9.2-4.5v4.4c0 .5.4.6.7.3l8.3-7.4c.4-.3.4-.8 0-1.1L13.4 3.9c-.3-.3-.7-.2-.7.3z'/>";
    TRASH = "<g stroke-width='1.3'><path d='M3.3 6.2h17.3M5.3 6.2l.9 14.2a1.6 1.6 0 0 0 1.6 1.5h8.4a1.6 1.6 0 0 0 1.6-1.5l.9-14.2M8.5 6V4.2A1.7 1.7 0 0 1 10.2 2.5h3.6a1.7 1.7 0 0 1 1.7 1.7V6'/><path stroke-width='1' d='M8.7 9l.3 10M12 9v10M15.2 9l-.3 10'/></g>";
    // Shown where the portrait would be, if there is no account.
    PERSON = "<g stroke-width='1.3'><circle cx='12' cy='8.5' r='3.7'/><path d='M4.8 19.5c.7-3.7 3.5-5.5 7.2-5.5s6.5 1.8 7.2 5.5'/></g>";
    // The pages of the settings and of instances.
    BACK = "<path stroke-width='1.9' d='M13.9 6.6L8.5 12l5.4 5.4'/>";
    SEARCH = "<g stroke-width='1.6'><circle cx='10.8' cy='10.8' r='5.6'/><path d='M15 15l4.3 4.3'/></g>";
    GENERAL = "<g stroke-width='1.5'><path d='M12 3.4l7.4 4.3v8.6L12 20.6l-7.4-4.3V7.7z'/><path d='M12 8.7l2.9 1.65v3.3L12 15.3l-2.9-1.65v-3.3z'/></g>";
    APPEARANCE = "<g stroke-width='1.5'><path d='M12 3.8a8.2 8.2 0 1 0 0 16.4c1.3 0 1.9-.8 1.9-1.7 0-1.2-1-1.5-1-2.6 0-1 .8-1.6 1.8-1.6h2.1c2 0 3.4-1.4 3.4-3.3 0-4.1-3.7-7.2-8.2-7.2z'/></g><g fill='#000' stroke='none'><circle cx='8' cy='12.4' r='1.15'/><circle cx='9.7' cy='8.4' r='1.15'/><circle cx='14' cy='7.8' r='1.15'/></g>";
    ACCOUNTS = "<g stroke-width='1.5'><path d='M12 3.4l7.4 4.3v8.6L12 20.6l-7.4-4.3V7.7z'/><circle cx='12' cy='10' r='2.3'/><path d='M7.6 17.4c.6-2.1 2.2-3.2 4.4-3.2s3.8 1.1 4.4 3.2'/></g>";
    GAME = "<g stroke-width='1.5'><path d='M8.2 7.2h7.6c2.4 0 3.9 1.5 4.3 3.9l.7 4c.3 1.6-.6 2.7-1.9 2.7-1 0-1.7-.5-2.3-1.4l-1-1.4H8.4l-1 1.4c-.6.9-1.3 1.4-2.3 1.4-1.3 0-2.2-1.1-1.9-2.700l.7-4c.4-2.4 1.9-3.9 4.3-3.900z'/><path d='M8.7 9.500v3M7.2 11h3'/><path stroke-width='1.9' d='M14.6 11.900v.01M16.6 10.100v.01'/></g>";
    JAVA = "<g stroke-width='1.5'><path d='M5.3 10.600h10.900v4.600a3.9 3.9 0 0 1-3.9 3.900H9.200a3.9 3.9 0 0 1-3.9-3.900z'/><path d='M16.3 11.800h1.100a2.1 2.1 0 0 1 0 4.300h-1.300M8.7 7.900c-.9-1.1.9-1.7 0-3M12.6 7.900c-.9-1.1.9-1.7 0-3'/></g>";
    CONTENT = "<g stroke-width='1.5'><path d='M4.2 9.300A1.5 1.5 0 0 1 5.7 7.800h3.100c-.5-.5-.8-1.1-.8-1.800a2.2 2.2 0 0 1 4.4 0c0 .7-.3 1.3-.8 1.800h3.100a1.5 1.5 0 0 1 1.5 1.500v2.700c.5-.5 1.1-.8 1.7-.8a2.2 2.2 0 0 1 0 4.400c-.6 0-1.2-.3-1.7-.8v3.300a1.5 1.5 0 0 1-1.5 1.500h-9a1.5 1.5 0 0 1-1.5-1.500z'/></g>";
    DOWNLOAD = "<g stroke-width='1.6'><path d='M12 4.200v10.400M7.9 10.700l4.1 4.1 4.1-4.100M5 19.300h14'/></g>";
    NETWORK = "<g stroke-width='1.4'><circle cx='12' cy='12' r='8.2'/><path d='M3.8 12h16.400M12 3.800c2.3 2.2 3.5 5 3.5 8.200s-1.2 6-3.5 8.200c-2.3-2.2-3.5-5-3.5-8.200s1.2-6 3.5-8.200z'/></g>";
    ADVANCED = "<g stroke-width='1.5'><rect x='3.6' y='5' width='16.8' height='14' rx='2.4'/><path d='M7.3 9.400l2.7 2.6-2.7 2.600M12.3 14.900h4.3'/></g>";
    OVERVIEW = "<g stroke-width='1.5'><path d='M12 3.400l7.4 4.300v8.600L12 20.600l-7.4-4.300V7.700z'/><path d='M4.8 7.900L12 12l7.2-4.100M12 12v8.4'/></g>";
    VERSION = "<g stroke-width='1.5'><path d='M12 4.200l8 4-8 4-8-4zM4 12.100l8 4 8-4M4 15.900l8 4 8-4'/></g>";
    WORLDS = "<g stroke-width='1.5'><circle cx='12' cy='12' r='8.2'/><path d='M4.3 9.300c2.3.2 3.5 1.2 3.7 2.7.2 1.3 1.8 1.2 2.1 2.5.3 1.5-.7 2.4-.5 5.300M13.5 4c-.5 1.7.3 2.7 1.7 3.1 1.3.4 1 1.9 2.2 2.3 1 .3 1.9-.2 2.5-.2'/></g>";
    SCREENSHOTS = "<g stroke-width='1.5'><rect x='3.6' y='5' width='16.8' height='14' rx='2.4'/><circle cx='8.5' cy='9.7' r='1.5'/><path d='M4 16.700l4.3-3.6 3 2.4 4-4.2 4.9 4.8'/></g>";
    SERVERS = "<g stroke-width='1.5'><rect x='4' y='4.6' width='16' height='6.6' rx='2'/><rect x='4' y='12.8' width='16' height='6.600' rx='2'/><path d='M12.6 7.9h3.900M12.6 16.1h3.900'/><path stroke-width='1.9' d='M7.7 7.900v.01M7.7 16.100v.01'/></g>";
    LOGS = "<g stroke-width='1.5'><path d='M6.9 3.900h7l4.2 4.200v10.100a1.9 1.9 0 0 1-1.9 1.900H6.900A1.9 1.9 0 0 1 5 18.200V5.800a1.9 1.9 0 0 1 1.9-1.900z'/><path d='M8.3 11h6.500M8.3 14h6.500M8.3 17h3.8'/></g>";
    RELOAD = "<g stroke-width='1.6'><path d='M18.6 12a6.7 6.7 0 1 1-2-4.800l2 1.900M18.7 4.900v4.300h-4.3'/></g>";
    WARNING = "<g stroke-width='1.5'><path d='M10.6 5L3.9 16.900a1.6 1.6 0 0 0 1.4 2.400h13.400a1.6 1.6 0 0 0 1.4-2.400L13.4 5a1.6 1.6 0 0 0-2.8 0z'/><path stroke-width='1.7' d='M12 9.600v4M12 16.400v.01'/></g>";
    CHECK = "<path stroke-width='2' d='M6 12.600l4 4 8-8.9'/>";
    PLUS = "<path stroke-width='1.7' d='M12 5.800v12.400M5.8 12h12.4'/>";
    CLOSE = "<path stroke-width='1.7' d='M7.4 7.400l9.2 9.200M16.6 7.400l-9.2 9.2'/>";
}

/// Shows an icon at a size in points.
pub fn icon(symbol: Symbol, size: f32) -> SymbolView {
    // Symbols are measured by the text they fit, which is 0.8 times as large.
    symbol.view().point_size(px(size * 0.8))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_unique_and_well_formed() {
        for (index, (name, drawing)) in ALL.iter().enumerate() {
            assert_eq!(
                drawing.matches('<').count(),
                drawing.matches("/>").count() + 2 * drawing.matches("</").count(),
                "{name}"
            );
            assert!(
                ALL[..index].iter().all(|(_, other)| other != drawing),
                "{name}"
            );
        }
    }
}
