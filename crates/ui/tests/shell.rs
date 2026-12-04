use std::collections::HashSet;
use ui::checklist::Checklist;
use ui::overview::Overview;
use ui::shell::{Layout, Message, Page, Shell, Target, BREAKPOINT, GROUPS, TABS};

#[test]
fn every_page_carries_a_unique_label_and_description() {
    let mut labels = HashSet::new();
    let mut descriptions = HashSet::new();
    for page in Page::ALL {
        assert!(!page.label().is_empty(), "{page:?} has no label");
        assert!(
            !page.description().is_empty(),
            "{page:?} has no description"
        );
        assert!(labels.insert(page.label()), "{page:?} repeats a label");
        assert!(
            descriptions.insert(page.description()),
            "{page:?} repeats a description"
        );
    }
    assert_eq!(labels.len(), Page::ALL.len());
}

#[test]
fn groups_cover_every_page_once_and_keep_the_sidebar_order() {
    let flattened: Vec<Page> = GROUPS
        .iter()
        .flat_map(|group| group.iter().copied())
        .collect();
    assert_eq!(flattened, Page::ALL.to_vec());
    assert_eq!(GROUPS.len(), 3);
    assert_eq!(GROUPS[0].len(), 9);
    assert_eq!(GROUPS[1].len(), 3);
    assert_eq!(GROUPS[2].len(), 2);
}

#[test]
fn tabs_are_real_pages_in_the_bottom_bar_order() {
    for tab in TABS {
        assert!(Page::ALL.contains(&tab), "{tab:?} is not a page");
    }
    assert_eq!(
        TABS,
        [Page::Overview, Page::Todo, Page::Map, Page::Checklist]
    );
    assert_eq!(Page::Overview.tab_label(), "Home");
    assert_eq!(Page::Map.tab_label(), "Map");
    assert_eq!(Page::Settings.tab_label(), "Settings");
}

#[test]
fn the_layout_switches_at_the_breakpoint() {
    assert_eq!(Layout::of(0.0), Layout::Narrow);
    assert_eq!(Layout::of(BREAKPOINT), Layout::Narrow);
    assert_eq!(Layout::of(BREAKPOINT - 0.1), Layout::Narrow);
    assert_eq!(Layout::of(BREAKPOINT + 0.1), Layout::Wide);
    assert_eq!(Layout::of(1280.0), Layout::Wide);
}

#[test]
fn the_focus_order_reaches_every_control_and_wraps() {
    let wide = Target::order(Layout::Wide, false);
    assert_eq!(wide.len(), Page::ALL.len());
    assert_eq!(
        wide.iter()
            .filter(|target| matches!(target, Target::Page(_)))
            .count(),
        Page::ALL.len()
    );

    let closed = Target::order(Layout::Narrow, false);
    assert_eq!(closed.len(), TABS.len() + 1);
    assert_eq!(closed.last(), Some(&Target::More));

    let open = Target::order(Layout::Narrow, true);
    assert_eq!(open.len(), Page::ALL.len() + 1);
    for page in Page::ALL {
        assert!(
            open.contains(&Target::Page(page)),
            "{page:?} is unreachable"
        );
    }

    assert_eq!(
        wide[wide.len() - 1].next(Layout::Wide, false, false),
        wide[0]
    );
    assert_eq!(
        wide[0].next(Layout::Wide, false, true),
        wide[wide.len() - 1]
    );
    assert_eq!(closed[0].next(Layout::Narrow, false, true), Target::More);
}

#[test]
fn tab_and_enter_walk_every_page() {
    let mut shell = Shell::new(1280.0, Overview::empty(), Checklist::empty());
    for (index, page) in Page::ALL.iter().copied().enumerate() {
        assert_eq!(shell.focus(), Target::Page(page), "focus on step {index}");
        shell.update(Message::Activate);
        assert_eq!(shell.page(), page, "routed to {page:?}");
        shell.update(Message::FocusNext);
    }
    assert_eq!(shell.focus(), Target::Page(Page::Overview));
    shell.update(Message::FocusPrevious);
    assert_eq!(shell.focus(), Target::Page(Page::Settings));
}

#[test]
fn the_more_panel_carries_the_pages_the_tabs_leave_out() {
    let mut shell = Shell::new(600.0, Overview::empty(), Checklist::empty());
    assert_eq!(shell.layout(), Layout::Narrow);
    shell.update(Message::FocusPrevious);
    assert_eq!(shell.focus(), Target::More);
    shell.update(Message::Activate);
    assert!(shell.more_open());
    shell.update(Message::FocusNext);
    assert_eq!(shell.focus(), Target::Page(Page::Walkthrough));
    shell.update(Message::Activate);
    assert_eq!(shell.page(), Page::Walkthrough);
    assert!(!shell.more_open());
}

#[test]
fn resizing_keeps_the_focus_on_a_control_that_exists() {
    let mut shell = Shell::new(1280.0, Overview::empty(), Checklist::empty());
    shell.update(Message::Page(Page::Settings));
    shell.update(Message::Resized(BREAKPOINT));
    assert_eq!(shell.layout(), Layout::Narrow);
    assert!(shell.more_open());
    assert!(Target::order(shell.layout(), shell.more_open()).contains(&shell.focus()));

    while shell.focus() != Target::Page(Page::Settings) {
        shell.update(Message::FocusNext);
    }

    shell.update(Message::Resized(1280.0));
    assert_eq!(shell.layout(), Layout::Wide);
    assert!(!shell.more_open());
    assert_eq!(shell.focus(), Target::Page(Page::Settings));
}

#[test]
fn overview_actions_open_their_pages() {
    let mut shell = Shell::new(1280.0, Overview::empty(), Checklist::empty());
    for (message, page) in [
        (ui::overview::Message::OpenChecklist, Page::Checklist),
        (ui::overview::Message::OpenThreads, Page::Threads),
        (ui::overview::Message::OpenTimeline, Page::Timeline),
    ] {
        shell.update(Message::Overview(message));
        assert_eq!(shell.page(), page);
        shell.update(Message::Page(Page::Overview));
    }
}

#[test]
fn checklist_messages_reach_the_page_state() {
    let mut shell = Shell::new(1280.0, Overview::empty(), Checklist::empty());
    shell.update(Message::Checklist(ui::checklist::Message::ShowQuest(false)));
    shell.update(Message::Checklist(ui::checklist::Message::HideCollected(
        true,
    )));
    assert!(!shell.checklist().show_quest);
    assert!(shell.checklist().hide_collected);
    shell.update(Message::Page(Page::Checklist));
    let _view = shell.view();
}

#[test]
fn a_typed_save_path_reaches_the_overview() {
    let mut shell = Shell::new(1280.0, Overview::empty(), Checklist::empty());
    shell.update(Message::Overview(ui::overview::Message::PathChanged(
        "C:\\saves".into(),
    )));
    assert_eq!(shell.overview().save_path, "C:\\saves");
}
