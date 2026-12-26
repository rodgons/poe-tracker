// The GPUI shell's side of core::app::Host: the state, and a channel that carries what changed
// to the UI thread, where the windows catch up.
use futures::channel::mpsc::UnboundedSender;
use poe_tracker_core::app::{AppState, Event, Host, Msg};
use std::sync::{mpsc::Sender, Arc, Mutex};

pub enum Ui {
    Event(Event),
    OpenMain(Option<&'static str>),
    /// a picture loaded: redraw what shows it
    Images,
    /// from the key listener and the frontmost-app watcher
    Key(Msg),
    /// the updater found or downloaded something
    Update(crate::updater::Status),
}

#[derive(Clone)]
pub struct Shell {
    pub state: Arc<AppState>,
    pub tx: UnboundedSender<Ui>,
    /// the key listener thread, told about new binds
    pub keys: Arc<Mutex<Option<Sender<Msg>>>>,
}

impl Shell {
    pub fn send(&self, ui: Ui) {
        let _ = self.tx.unbounded_send(ui);
    }
}

impl Host for Shell {
    fn state(&self) -> &AppState {
        &self.state
    }
    fn emit(&self, event: Event) {
        if let Event::Binds(b) = &event {
            if let Some(tx) = self.keys.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
                let _ = tx.send(Msg::Rebind(Box::new(b.clone())));
            }
        }
        self.send(Ui::Event(event));
    }
    fn open_main(&self, section: Option<&'static str>) {
        self.send(Ui::OpenMain(section));
    }
}
