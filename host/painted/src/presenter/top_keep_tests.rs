//! A menu that stays open at a pick (`keepsMenuPresented`): which rows keep
//! it open in a shell's window and over a desktop page, and what it shows
//! after the pick.
use super::*;
use exact_runner::Value;

/// `menu` keeps itself open: Kept (checkable), Refused (`false`), Hides (hides
/// the menu), Link, Opens (opens `sub`, which says nothing) and Drops (removes
/// the menu). `plain` says nothing: Unsaid, and Row kept (`true`).
const APP: &str = r#"component App
  state kept = false
  state said = "nothing"
  state shown = true
  action flip
    kept = !kept
  action say
    said = "said"
  action drop
    shown = false
  view
    column width="100%" height="100%" align-items="flex-start"
      button popovertarget="menu" testId="open-menu" height=30
        text "Menu"
      button popovertarget="plain" testId="open-plain" height=30
        text "Plain"
      button -exact-menu="status" popovertarget="menu" testId="open-status" height=30
        text "Status"
      if shown
        column id="menu" popover="auto" role="menu" keepsMenuPresented=true
          button role="menuitemcheckbox" aria-checked=kept press=flip testId="kept"
            text "Kept"
          button press=say keepsMenuPresented=false testId="refused"
            text "Refused"
          button press=say popovertarget="menu" popovertargetaction="hide" testId="hides"
            text "Hides"
          link href="/help" press=say testId="link"
            text "Link"
          button press=say popovertarget="sub" testId="opens"
            text "Opens"
          button press=drop testId="drops"
            text "Drops"
      column id="sub" popover="auto" role="menu"
        button press=say testId="sub-row"
          text "Nested"
      column id="plain" popover="auto" role="menu"
        button press=say testId="unsaid"
          text "Unsaid"
        button press=flip keepsMenuPresented=true testId="row-kept"
          text "Row kept"
"#;

struct Nothing;
impl SurfacePainter for Nothing {
    fn record(&mut self, _: (f32, f32), _: f32, _: &mut dyn FnMut(&mut dyn Backend)) -> Vec<u32> {
        Vec::new()
    }
}

fn boot() -> Presenter<()> {
    let (p, error) = Presenter::boot_with_fixture_fonts(
        &crate::test_plan(APP),
        (),
        (400., 800.),
        1.,
        PathBuf::new(),
        PainterChoice::Cpu,
    )
    .unwrap();
    assert!(error.is_none(), "{error:?}");
    p
}

/// Menus in a shell's windows, as on Android.
fn windowed() -> Presenter<()> {
    let mut p = boot();
    p.serve_requests();
    p.serve_windows(Box::new(Nothing));
    p
}

fn id(p: &Presenter<()>, name: &str) -> ViewId {
    let kernel = p.host().kernel();
    kernel
        .node_by_key(kernel.find_by_test_id(name)[0])
        .unwrap()
        .id
}

fn open(p: &Presenter<()>) -> Option<String> {
    let node = p.host().kernel().node(p.surface()?.node)?;
    node.props.str(PropId::Id).map(str::to_string)
}

fn invoke(p: &mut Presenter<()>, name: &str) {
    let view = id(p, name);
    p.invoke(view, 0.0, true);
    p.run_commands(|| ());
}

/// Touch the open surface's row for `name`, lift there, and let the surface
/// follow what the pick changed.
fn choose(p: &mut Presenter<()>, name: &str) {
    let node = id(p, name);
    let shown = p.surface().expect("a surface is open");
    let (serial, target) = (shown.serial, shown.targets.iter().find(|t| t.node == node));
    let (x, y, w, h) = target.expect("a row for the node").rect;
    for action in [0, 1] {
        p.surface_tool(serial, action, (x + w / 2.0, y + h / 2.0), 1, 0.0);
    }
    p.run_commands(|| ());
}

fn checked(p: &Presenter<()>, name: &str) -> bool {
    let node = id(p, name);
    let shown = p.surface().expect("a surface is open");
    shown
        .plan
        .rows()
        .find(|row| row.node == node)
        .unwrap()
        .checked
}

fn said(p: &Presenter<()>) -> Option<&Value> {
    p.host().runner().slot("said")
}

#[test]
fn a_kept_pick_leaves_the_menu_open_and_shows_its_new_state() {
    let mut p = windowed();
    invoke(&mut p, "open-menu");
    let serial = p.surface().unwrap().serial;
    assert!(!checked(&p, "kept"));
    choose(&mut p, "kept");
    assert_eq!(open(&p).as_deref(), Some("menu"));
    assert_eq!(p.surface().unwrap().serial, serial, "the same window");
    assert!(checked(&p, "kept"));
    choose(&mut p, "kept");
    assert_eq!(open(&p).as_deref(), Some("menu"));
    assert!(!checked(&p, "kept"));
}

#[test]
fn a_row_of_a_menu_that_says_nothing_keeps_it_open_by_its_own_attribute() {
    let mut p = windowed();
    invoke(&mut p, "open-plain");
    choose(&mut p, "row-kept");
    assert_eq!(open(&p).as_deref(), Some("plain"));
    assert_eq!(p.host().runner().slot("kept"), Some(&Value::Bool(true)));
    choose(&mut p, "unsaid");
    assert_eq!(open(&p), None);
    assert_eq!(said(&p), Some(&Value::str("said")));
}

#[test]
fn rows_that_refuse_hide_follow_a_link_or_open_something_close_the_menu() {
    for (row, then) in [
        ("refused", None),
        ("hides", None),
        ("link", None),
        ("opens", Some("sub")),
    ] {
        let mut p = windowed();
        invoke(&mut p, "open-menu");
        choose(&mut p, row);
        assert_eq!(open(&p).as_deref(), then, "{row}");
        assert_eq!(said(&p), Some(&Value::str("said")), "{row}");
    }
}

#[test]
fn a_menus_value_does_not_reach_the_submenu_its_row_opens() {
    let mut p = windowed();
    invoke(&mut p, "open-menu");
    choose(&mut p, "opens");
    assert_eq!(open(&p).as_deref(), Some("sub"));
    choose(&mut p, "sub-row");
    assert_eq!(open(&p), None);
}

#[test]
fn a_kept_pick_that_removes_the_menu_closes_it() {
    let mut p = windowed();
    invoke(&mut p, "open-menu");
    choose(&mut p, "drops");
    assert_eq!(open(&p), None);
}

#[test]
fn a_status_items_menu_closes_at_a_kept_pick() {
    let mut p = boot();
    p.serve_overlays();
    p.frame();
    let invoker = id(&p, "open-status");
    assert!(p.open_status_menu(invoker, (800., 600.), true, true, 0.));
    choose(&mut p, "kept");
    assert_eq!(open(&p), None);
    assert_eq!(p.host().runner().slot("kept"), Some(&Value::Bool(true)));
}

#[test]
fn enter_on_a_kept_row_keeps_the_menu_open_and_the_focus_on_the_row() {
    let mut p = windowed();
    invoke(&mut p, "open-menu");
    let serial = p.surface().unwrap().serial;
    p.surface_tool(serial, event::DOWN, (0., 0.), 0, 1.);
    let focused = |p: &Presenter<()>| {
        let open = p.top.open.as_ref().expect("the menu is open");
        open.layout.targets[open.focused.unwrap()].node
    };
    assert_eq!(focused(&p), id(&p, "kept"));
    p.surface_tool(serial, event::ENTER, (0., 0.), 0, 2.);
    p.run_commands(|| ());
    assert_eq!(open(&p).as_deref(), Some("menu"));
    assert_eq!(focused(&p), id(&p, "kept"));
    assert!(checked(&p, "kept"));
}

/// Desktop Linux paints its menus over the page; on Windows a pick closes
/// the menu, as WinUI's `MenuFlyout` does.
#[test]
fn a_menu_over_a_desktop_page_stays_open_except_on_windows() {
    let mut p = boot();
    p.serve_overlays();
    p.frame();
    invoke(&mut p, "open-menu");
    choose(&mut p, "kept");
    let stays = !cfg!(target_os = "windows");
    assert_eq!(open(&p).is_some(), stays);
    assert_eq!(p.host().runner().slot("kept"), Some(&Value::Bool(true)));
}
