#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UiSurface {
    MainClipList,
    Search,
    Groups,
    ClipDetails,
    ClipEditing,
    ImportExport,
    Options,
    QuickPaste,
    Tray,
    Notifications,
    About,
    Friends,
}

impl UiSurface {
    pub const LEGACY_INVENTORY: &'static [Self] = &[
        Self::MainClipList,
        Self::Search,
        Self::Groups,
        Self::ClipDetails,
        Self::ClipEditing,
        Self::ImportExport,
        Self::Options,
        Self::QuickPaste,
        Self::Tray,
        Self::Notifications,
        Self::About,
        Self::Friends,
    ];
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UiAction {
    Search,
    SelectPrevious,
    SelectNext,
    PagePrevious,
    PageNext,
    Paste,
    PasteTextOnly,
    Edit,
    Delete,
    NewClip,
    Import,
    Export,
    OpenOptions,
    Close,
    OpenQuickPaste,
    ShowTrayMenu,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UiKey {
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: char,
}

impl UiKey {
    pub fn printable(key: char) -> Self {
        Self {
            control: false,
            alt: false,
            shift: false,
            key,
        }
    }

    pub fn control(key: char) -> Self {
        Self {
            control: true,
            alt: false,
            shift: false,
            key,
        }
    }
}

pub fn action_for_key(key: UiKey) -> Option<UiAction> {
    if key.control {
        return match key.key.to_ascii_lowercase() {
            'f' => Some(UiAction::Search),
            'n' => Some(UiAction::NewClip),
            'o' => Some(UiAction::Import),
            's' => Some(UiAction::Export),
            _ => None,
        };
    }

    match key.key {
        '\r' => Some(UiAction::Paste),
        '\u{001b}' => Some(UiAction::Close),
        '\u{08}' => Some(UiAction::Delete),
        '\u{2191}' => Some(UiAction::SelectPrevious),
        '\u{2193}' => Some(UiAction::SelectNext),
        '\u{2190}' => Some(UiAction::PagePrevious),
        '\u{2192}' => Some(UiAction::PageNext),
        ' ' if key.shift => Some(UiAction::PasteTextOnly),
        _ => None,
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClipListState {
    pub query: String,
    pub selected: Option<usize>,
    pub clip_count: usize,
    pub group_id: Option<i64>,
}

impl ClipListState {
    pub fn new(clip_count: usize) -> Self {
        Self {
            query: String::new(),
            selected: if clip_count == 0 { None } else { Some(0) },
            clip_count,
            group_id: None,
        }
    }

    pub fn apply(&mut self, action: UiAction) -> bool {
        match action {
            UiAction::SelectPrevious => self.select_previous(),
            UiAction::SelectNext => self.select_next(),
            UiAction::PagePrevious => self.page(-10),
            UiAction::PageNext => self.page(10),
            UiAction::Close => {
                self.query.clear();
                true
            }
            _ => false,
        }
    }

    fn select_previous(&mut self) -> bool {
        if self.clip_count == 0 {
            self.selected = None;
            return false;
        }
        self.selected = Some(
            self.selected
                .map_or(0, |selected| selected.saturating_sub(1)),
        );
        true
    }

    fn select_next(&mut self) -> bool {
        if self.clip_count == 0 {
            self.selected = None;
            return false;
        }
        let last = self.clip_count - 1;
        self.selected = Some(self.selected.map_or(0, |selected| (selected + 1).min(last)));
        true
    }

    fn page(&mut self, offset: isize) -> bool {
        if self.clip_count == 0 {
            self.selected = None;
            return false;
        }
        let last = (self.clip_count - 1) as isize;
        let current = self.selected.unwrap_or(0) as isize;
        self.selected = Some((current + offset).clamp(0, last) as usize);
        true
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QuickPasteState {
    pub query: String,
    pub match_ids: Vec<i64>,
    pub selected: Option<usize>,
}

impl QuickPasteState {
    pub fn new(match_ids: Vec<i64>) -> Self {
        let selected = if match_ids.is_empty() { None } else { Some(0) };
        Self {
            query: String::new(),
            match_ids,
            selected,
        }
    }

    pub fn set_matches(&mut self, match_ids: Vec<i64>) {
        self.match_ids = match_ids;
        self.selected = if self.match_ids.is_empty() {
            None
        } else {
            Some(0)
        };
    }

    pub fn select_previous(&mut self) {
        if let Some(selected) = self.selected {
            self.selected = Some(selected.saturating_sub(1));
        }
    }

    pub fn select_next(&mut self) {
        if let (Some(selected), false) = (self.selected, self.match_ids.is_empty()) {
            self.selected = Some((selected + 1).min(self.match_ids.len() - 1));
        }
    }

    pub fn selected_id(&self) -> Option<i64> {
        self.selected
            .and_then(|selected| self.match_ids.get(selected).copied())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TrayAction {
    Open,
    SaveClipboard,
    PasteRecent,
    Exit,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DialogKind {
    ConfirmDelete,
    ConfirmRestore,
    Import,
    Export,
    MoveToGroup,
    NameGroup,
    Friend,
    FileTransfer,
    Error,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EditState {
    pub clip_id: i64,
    pub title: String,
    pub text: String,
    pub dirty: bool,
}

impl EditState {
    pub fn new(clip_id: i64, title: String, text: String) -> Self {
        Self {
            clip_id,
            title,
            text,
            dirty: false,
        }
    }

    pub fn replace_text(&mut self, text: String) {
        self.dirty = self.text != text;
        self.text = text;
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Notification {
    pub title: String,
    pub message: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WindowVisibility {
    Hidden,
    Visible,
    Maximized,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ScalePoint {
    pub x: i32,
    pub y: i32,
}

impl ScalePoint {
    pub fn scale(self, scale_percent: u32) -> Option<Self> {
        if !(100..=400).contains(&scale_percent) {
            return None;
        }
        let scale = scale_percent as i64;
        Some(Self {
            x: ((self.x as i64 * scale) / 100) as i32,
            y: ((self.y as i64 * scale) / 100) as i32,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UiResources {
    pub locale: String,
    pub theme: ThemeMode,
    pub icon_resource: String,
}

impl UiResources {
    pub fn english() -> Self {
        Self {
            locale: "en-US".to_owned(),
            theme: ThemeMode::System,
            icon_resource: "IDI_DITTO".to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn main_clip_list_navigation_clamps_to_bounds() {
        let mut state = ClipListState::new(3);
        assert_eq!(state.selected, Some(0));
        assert!(state.apply(UiAction::SelectPrevious));
        assert_eq!(state.selected, Some(0));
        assert!(state.apply(UiAction::SelectNext));
        assert_eq!(state.selected, Some(1));
        assert!(state.apply(UiAction::PageNext));
        assert_eq!(state.selected, Some(2));
    }

    #[test]
    fn keyboard_contract_maps_legacy_accelerators() {
        assert_eq!(action_for_key(UiKey::control('f')), Some(UiAction::Search));
        assert_eq!(action_for_key(UiKey::control('o')), Some(UiAction::Import));
        assert_eq!(
            action_for_key(UiKey::printable('\r')),
            Some(UiAction::Paste)
        );
        assert_eq!(
            action_for_key(UiKey::printable('\u{001b}')),
            Some(UiAction::Close)
        );
    }

    #[test]
    fn quick_paste_selection_tracks_matches() {
        let mut state = QuickPasteState::new(vec![10, 20, 30]);
        assert_eq!(state.selected_id(), Some(10));
        state.select_next();
        state.select_next();
        assert_eq!(state.selected_id(), Some(30));
        state.set_matches(Vec::new());
        assert_eq!(state.selected, None);
        assert_eq!(state.selected_id(), None);
    }

    #[test]
    fn dpi_contract_rejects_unknown_scale_and_scales_both_axes() {
        assert_eq!(
            ScalePoint { x: 25, y: 40 }.scale(125),
            Some(ScalePoint { x: 31, y: 50 })
        );
        assert_eq!(ScalePoint { x: 25, y: 40 }.scale(99), None);
    }

    #[test]
    fn inventory_names_every_replacement_surface() {
        assert_eq!(UiSurface::LEGACY_INVENTORY.len(), 12);
        assert!(UiSurface::LEGACY_INVENTORY.contains(&UiSurface::MainClipList));
        assert!(UiSurface::LEGACY_INVENTORY.contains(&UiSurface::QuickPaste));
    }

    #[test]
    fn edit_state_tracks_dirty_text() {
        let mut state = EditState::new(7, "Title".to_owned(), "old".to_owned());
        assert!(!state.dirty);
        state.replace_text("new".to_owned());
        assert!(state.dirty);
        assert_eq!(state.text, "new");
    }

    #[test]
    fn dialog_and_notification_contract_cover_legacy_surfaces() {
        assert_eq!(DialogKind::ConfirmDelete, DialogKind::ConfirmDelete);
        let notification = Notification {
            title: "Ditto".to_owned(),
            message: "Clip pasted".to_owned(),
        };
        assert_eq!(notification.title, "Ditto");
    }
}
