//! Pure state transitions.

use crate::core::event::{AppEvent, Command, Effects};
use crate::core::model::resource_for;
use crate::core::player::{PlaybackStatus, PlayerCommand, PlayerEvent, Volume};
use crate::core::state::{AppState, Focus, PlaybackState, UiMode};
use std::time::Duration;

pub(crate) fn is_help_query(query: &str) -> bool {
    let q = query.trim().trim_start_matches('/');
    !q.is_empty() && q.eq_ignore_ascii_case("help")
}

pub fn update(state: &mut AppState, event: AppEvent) -> Effects {
    match event {
        AppEvent::Resize { width, height } => { state.size = (width, height); Effects::none() }
        AppEvent::Tick => { state.tick = state.tick.wrapping_add(1); Effects::none() }
        AppEvent::Quit => { state.should_quit = true; Effects::player(vec![PlayerCommand::Shutdown]) }
        AppEvent::Input(cmd) => apply_command(state, cmd),
        AppEvent::Playback(pe) => apply_player_event(state, pe),
    }
}

fn apply_command(state: &mut AppState, cmd: Command) -> Effects {
    match cmd {
        Command::None => Effects::none(),
        Command::Quit => { state.should_quit = true; Effects::player(vec![PlayerCommand::Shutdown]) }
        Command::Up => { move_up(state); Effects::none() }
        Command::Down => { move_down(state); Effects::none() }
        Command::Left | Command::FocusLeft => { state.focus = state.focus.left(); Effects::none() }
        Command::Right | Command::FocusRight => { state.focus = state.focus.right(); Effects::none() }
        Command::Select => select_current(state),
        Command::TogglePause => toggle_pause(state),
        Command::Next => advance(state, Direction::Next),
        Command::Previous => advance(state, Direction::Previous),
        Command::VolumeUp => set_volume(state, state.volume.saturating_add_step()),
        Command::VolumeDown => set_volume(state, state.volume.saturating_sub_step()),
        Command::Search => { match state.mode { UiMode::Search => { state.mode = UiMode::Normal; state.search_query.clear() }, _ => state.mode = UiMode::Search } Effects::none() }
        Command::SearchInput(c) => { if state.mode == UiMode::Search { state.search_query.push(c); } Effects::none() }
        Command::SearchBackspace => { if state.mode == UiMode::Search { state.search_query.pop(); } Effects::none() }
        Command::SearchSubmit => { let help = is_help_query(&state.search_query); state.search_query.clear(); state.mode = if help { UiMode::Help } else { UiMode::Normal }; if help { state.status_line = "/help — Esc to close".into(); } Effects::none() }
        Command::SearchCancel => { state.mode = UiMode::Normal; state.search_query.clear(); Effects::none() }
        Command::Help => { state.mode = if state.mode == UiMode::Help { UiMode::Normal } else { UiMode::Help }; Effects::none() }
        Command::CycleTheme => { state.theme_kind = state.theme_kind.cycle(); state.status_line = format!("theme: {}", state.theme_kind.label()); Effects::none() }
        Command::ToggleDisplayVideo => { state.display_video = !state.display_video; state.status_line = if state.display_video { "display video on — Enter to apply".into() } else { "display video off — Enter to apply".into() }; Effects::none() }
        Command::ShowErrors => { state.mode = UiMode::Errors; state.status_line = "session errors — j/k to navigate, c to clear, Esc/e to close".into(); Effects::none() }
        Command::CloseErrors => { state.mode = UiMode::Normal; Effects::none() }
        Command::ErrorUp => { state.error_selected = state.error_selected.saturating_sub(1); Effects::none() }
        Command::ErrorDown => { if !state.errors.is_empty() { state.error_selected = (state.error_selected + 1).min(state.errors.len() - 1); } Effects::none() }
        Command::ClearErrors => { state.errors.clear(); state.error_selected = 0; state.status_line = "session errors cleared".into(); Effects::none() }
    }
}

#[derive(Clone, Copy)] enum Direction { Next, Previous }
fn move_up(state: &mut AppState) { if state.focus == Focus::Right || state.focus == Focus::Center { state.queue.select_up(); } }
fn move_down(state: &mut AppState) { if state.focus == Focus::Right || state.focus == Focus::Center { state.queue.select_down(); } }

fn select_current(state: &mut AppState) -> Effects {
    if state.queue.is_empty() { state.status_line = "queue is empty".into(); return Effects::none(); }
    let id = state.queue.select_current_from_selected();
    let Some(entry) = state.queue.current_entry().cloned() else { return Effects::none(); };
    let resource = resource_for(&entry);
    state.playback = PlaybackState { status: PlaybackStatus::Loading, current: id, position: Duration::ZERO, duration: entry.track.duration };
    state.status_line = format!("loading: {}", entry.track.title);
    Effects::player(vec![PlayerCommand::Load(resource)])
}

fn advance(state: &mut AppState, dir: Direction) -> Effects {
    let id = match dir { Direction::Next => state.queue.next(), Direction::Previous => state.queue.previous() };
    match id {
        Some(_) => { let Some(entry) = state.queue.current_entry().cloned() else { return Effects::none(); }; let resource = resource_for(&entry); state.playback = PlaybackState { status: PlaybackStatus::Loading, current: state.queue.current_entry().map(|e| e.id.clone()), position: Duration::ZERO, duration: entry.track.duration }; state.status_line = format!("loading: {}", entry.track.title); Effects::player(vec![PlayerCommand::Load(resource)]) }
        None => { state.playback.status = PlaybackStatus::Stopped; state.playback.position = Duration::ZERO; Effects::player(vec![PlayerCommand::Stop]) }
    }
}

fn toggle_pause(state: &mut AppState) -> Effects {
    match state.playback.status {
        PlaybackStatus::Playing => { state.playback.status = PlaybackStatus::Paused; Effects::player(vec![PlayerCommand::Pause]) }
        PlaybackStatus::Paused => { state.playback.status = PlaybackStatus::Playing; Effects::player(vec![PlayerCommand::Resume]) }
        PlaybackStatus::Stopped | PlaybackStatus::Ended | PlaybackStatus::Error => select_current(state),
        _ => Effects::player(vec![PlayerCommand::TogglePause]),
    }
}
fn set_volume(state: &mut AppState, volume: Volume) -> Effects { state.volume = volume; Effects::player(vec![PlayerCommand::SetVolume(volume)]) }

fn apply_player_event(state: &mut AppState, event: PlayerEvent) -> Effects {
    match event {
        PlayerEvent::Started => { state.playback.status = PlaybackStatus::Playing; Effects::none() }
        PlayerEvent::Paused => { state.playback.status = PlaybackStatus::Paused; Effects::none() }
        PlayerEvent::Resumed => { state.playback.status = PlaybackStatus::Playing; Effects::none() }
        PlayerEvent::Stopped => { state.playback.status = PlaybackStatus::Stopped; state.playback.position = Duration::ZERO; Effects::none() }
        PlayerEvent::PositionChanged(pos) => { state.playback.position = pos; Effects::none() }
        PlayerEvent::DurationKnown(d) => { state.playback.duration = Some(d); Effects::none() }
        PlayerEvent::Seeked(pos) => { state.playback.position = pos; Effects::none() }
        PlayerEvent::Buffering(b) => { state.playback.status = if b { PlaybackStatus::Buffering } else if state.playback.status == PlaybackStatus::Buffering { PlaybackStatus::Playing } else { state.playback.status }; Effects::none() }
        PlayerEvent::TrackEnded => { state.playback.status = PlaybackStatus::Ended; state.status_line = "track ended".into(); Effects::none() }
        PlayerEvent::NextRequested => apply_command(state, Command::Next),
        PlayerEvent::PreviousRequested => apply_command(state, Command::Previous),
        PlayerEvent::VolumeChanged(v) => { state.volume = v; Effects::player(vec![PlayerCommand::SetVolume(v)]) }
        PlayerEvent::Error(err) => { let message = format!("playback error: {err}"); state.playback.status = PlaybackStatus::Error; state.status_line = message.clone(); state.push_error(message); Effects::none() }
        PlayerEvent::ProcessTerminated => { let message = "player process terminated".to_string(); state.playback.status = PlaybackStatus::Error; state.status_line = message.clone(); state.push_error(message); Effects::none() }
        PlayerEvent::Reconnected => { state.status_line = "player reconnected".into(); Effects::none() }
        PlayerEvent::StreamTitle(title) => { state.status_line = format!("stream: {title}"); Effects::none() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::state::AppState;

    #[test]
    fn errors_open_close_clear_and_are_session_only() {
        let mut s = AppState::new_mock();
        update(&mut s, AppEvent::Input(Command::ShowErrors));
        assert_eq!(s.mode, UiMode::Errors);
        update(&mut s, AppEvent::Input(Command::ErrorDown));
        update(&mut s, AppEvent::Playback(PlayerEvent::Error(crate::core::player::PlayerError::Unavailable("mpv missing".into()))));
        assert_eq!(s.errors.len(), 1);
        update(&mut s, AppEvent::Input(Command::ClearErrors));
        assert!(s.errors.is_empty());
        update(&mut s, AppEvent::Input(Command::CloseErrors));
        assert_eq!(s.mode, UiMode::Normal);
    }
}
