//! The table of protocol 4: every method with its parameters, answer and effect, and every event with its data. One
//! list each, from which both the Rust side ([`METHODS`], [`EVENTS`]) and the schema are made, so they cannot differ.

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde_json::{Map, Value};

use crate::command_event::CommandEvent;
use crate::composes::{Done, PageSetup, Proposal};
use crate::empty::Empty;
use crate::exports::{ExportOffice, FileToSave};
use crate::presence_events::{HeldEvent, PeopleEvent};
use crate::previews::PreviewsEvent;
use crate::session::{Branch, ChatMessage, Checkpoint, LogEntry, Person, UndoState};
use crate::session_events::{
    ConnectedEvent, EphemeralEvent, HistoryEvent, LeftEvent, OfflineBranchEvent, OtherWaitedEvent, OutEvent,
    ReleasedEvent, SwitchedEvent, WaitingEvent,
};
use crate::session_methods::{
    AddUser, Chat, ChatLimit, CodeMade, Discarded, Locale, LogLimit, NewCode, PeekBranch, PeekRevision, Regions,
    Revision, RosterEntry, SaveCheckpoint, Saved, Snapshot, Undone, Where,
};
use crate::text_events::{LanguageEvent, NamedEvent, PageEvent, ProposalsEvent, TextEventBatch};
use crate::text_methods::{
    AddParagraphs, Look, MoveSection, OneParagraph, OneProposal, Outline, ParagraphAdded, Paragraphs, ParagraphsAdded,
    ParagraphsRead, Propose, ProposeWords, Proposed, ReadParagraphs, ReplaceText, ReplaceWords, Sections, SetPage,
    SetParagraphLanguage, SetStyle, SetWordsLanguage, Written,
};

/// What running a method does to the document (D2026); it decides who may run it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// Reads, for anybody.
    Read,
    /// Reads what a window shows; a replay may answer it from the past.
    View,
    /// Changes the document: one step of its history.
    Command,
    /// Changes how it prints.
    Print,
    /// Moves in its history.
    History,
    /// Tells the others something, without changing the document.
    Shared,
    /// Changes who may do what.
    People,
    /// Concerns this window alone.
    Private,
}

/// A method of the protocol: its name and its effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Method {
    /// Its name on the wire.
    pub name: &'static str,
    /// What running it does to the document.
    pub effect: Effect,
}

macro_rules! protocol_table {
    (
        methods { $($method:ident($params:ty) -> $answer:ty, $effect:ident;)* }
        events { $($event:ident: $data:ty;)* }
    ) => {
        /// Every method of protocol 4 typed so far, in the order of the table.
        pub const METHODS: &[Method] = &[$(Method { name: stringify!($method), effect: Effect::$effect }),*];

        /// The name of every event of protocol 4 typed so far, in the order of the table.
        pub const EVENTS: &[&str] = &[$(stringify!($event)),*];

        /// The schema of the methods: for each, its parameters, its answer and its effect.
        pub(crate) fn methods(generator: &mut SchemaGenerator) -> Schema {
            let mut properties = Map::new();
            $(properties.insert(
                stringify!($method).to_owned(),
                method::<$params, $answer>(generator, Effect::$effect),
            );)*
            table("Methods", "Every method: its parameters, its answer and its effect.", &properties)
        }

        /// The schema of the events: for each, what its data carries.
        pub(crate) fn events(generator: &mut SchemaGenerator) -> Schema {
            let mut properties = Map::new();
            $(properties.insert(stringify!($event).to_owned(), generator.subschema_for::<$data>().to_value());)*
            table("Events", "Every event: what its data carries.", &properties)
        }
    };
}

protocol_table! {
    methods {
        // M2: the session and its history (protocol 4, part 3c)
        ping(Empty) -> Where, Read;
        set_locale(Locale) -> Locale, Private;
        snapshot(Empty) -> Snapshot, View;
        branches(Empty) -> Vec<Branch>, Read;
        peek_branch(PeekBranch) -> Snapshot, Read;
        peek_revision(PeekRevision) -> Revision, Read;
        log(LogLimit) -> Vec<LogEntry>, View;
        chat(Chat) -> ChatMessage, Shared;
        chat_log(ChatLimit) -> Vec<ChatMessage>, Read;
        checkpoints(Empty) -> Vec<Checkpoint>, View;
        save_checkpoint(SaveCheckpoint) -> Saved, Shared;
        discard_side_history(Empty) -> Discarded, History;
        history(Empty) -> UndoState, Read;
        undo(Empty) -> Undone, History;
        redo(Empty) -> Undone, History;
        presence(Regions) -> Empty, Read;
        lock(Regions) -> Empty, Shared;
        unlock(Empty) -> Empty, Shared;
        roster(Empty) -> Vec<RosterEntry>, Read;
        // Inviting (Taiga #1214)
        add_user(AddUser) -> CodeMade, People;
        new_code(NewCode) -> CodeMade, People;
        // M3: composes' text (part 3f)
        paragraphs(Empty) -> Paragraphs, View;
        proposals(Empty) -> Vec<Proposal>, View;
        replace_text(ReplaceText) -> Written, Command;
        replace_words(ReplaceWords) -> Written, Command;
        add_paragraph_after(OneParagraph) -> ParagraphAdded, Command;
        add_paragraphs(AddParagraphs) -> ParagraphsAdded, Command;
        move_section(MoveSection) -> Done, Command;
        set_style(SetStyle) -> Done, Command;
        set_paragraph_language(SetParagraphLanguage) -> Done, Command;
        set_words_language(SetWordsLanguage) -> Done, Command;
        propose(Propose) -> Proposed, Command;
        propose_words(ProposeWords) -> Proposed, Command;
        accept_proposal(OneProposal) -> Done, Command;
        reject_proposal(OneProposal) -> Done, Command;
        look(Look) -> Empty, View;
        hold(Look) -> Empty, Shared;
        read_paragraphs(ReadParagraphs) -> ParagraphsRead, Read;
        outline(Empty) -> Outline, Read;
        sections(Empty) -> Sections, Read;
        page(Empty) -> PageSetup, View;
        set_page(SetPage) -> Done, Print;
        // Export (Taiga #1235)
        export_office(ExportOffice) -> FileToSave, Read;
        cancel_export(Empty) -> Empty, Private;
    }
    events {
        // M2 (part 3d)
        command: CommandEvent;
        history: HistoryEvent;
        checkpoint: Checkpoint;
        chat: ChatMessage;
        joined: Person;
        left: LeftEvent;
        switched: SwitchedEvent;
        rebuilt: Empty;
        waiting: WaitingEvent;
        released: ReleasedEvent;
        offline_branch: OfflineBranchEvent;
        ephemeral: EphemeralEvent;
        // M3 (part 3g)
        text: TextEventBatch;
        proposals: ProposalsEvent;
        page: PageEvent;
        language: LanguageEvent;
        // The first P2P cut (Taiga #1053): lock sessions and devices
        named: NamedEvent;
        connected: ConnectedEvent;
        other_waited: OtherWaitedEvent;
        // Presence between the device's own windows (D3107)
        held: HeldEvent;
        people: PeopleEvent;
        // The previews of lock sessions, as one set (D3133)
        previews: PreviewsEvent;
        // Who may work on the document (Taiga #1214): ask for `roster` anew; and the person is out
        roster_changed: Empty;
        out: OutEvent;
    }
}

fn method<P: JsonSchema, A: JsonSchema>(generator: &mut SchemaGenerator, effect: Effect) -> Value {
    json_schema!({
        "type": "object",
        "properties": {
            "params": generator.subschema_for::<P>(),
            "result": generator.subschema_for::<A>(),
            "effect": { "const": effect.name() },
        },
        "required": ["params", "result", "effect"],
        "additionalProperties": false,
    })
    .to_value()
}

fn table(title: &str, description: &str, properties: &Map<String, Value>) -> Schema {
    let required: Vec<&String> = properties.keys().collect();
    json_schema!({
        "title": title,
        "description": description,
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

impl Effect {
    /// Its name on the wire.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::View => "view",
            Self::Command => "command",
            Self::Print => "print",
            Self::History => "history",
            Self::Shared => "shared",
            Self::People => "people",
            Self::Private => "private",
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    fn effect(name: &str) -> Effect {
        METHODS.iter().find(|method| method.name == name).unwrap().effect
    }

    #[test]
    fn the_table_has_the_19_methods_of_m2_the_21_of_m3_the_2_for_inviting_and_the_2_for_export_each_once() {
        assert_eq!(METHODS.len(), 44);
        let names: HashSet<_> = METHODS.iter().map(|method| method.name).collect();
        assert_eq!(names.len(), METHODS.len());
        for dropped in ["answer_restore", "propose_restore", "changes_since", "restore_policy"] {
            assert!(!names.contains(dropped), "{dropped} is dropped in protocol 4");
        }
    }

    #[test]
    fn each_method_has_the_effect_of_protocol_4_part_2() {
        assert_eq!(effect("ping"), Effect::Read);
        assert_eq!(effect("set_locale"), Effect::Private);
        assert_eq!(effect("undo"), Effect::History);
        assert_eq!(effect("lock"), Effect::Shared);
        assert_eq!(effect("look"), Effect::View);
        assert_eq!(effect("hold"), Effect::Shared);
        assert_eq!(effect("replace_text"), Effect::Command);
        assert_eq!(effect("set_page"), Effect::Print);
        assert_eq!(
            (effect("export_office"), effect("cancel_export")),
            (Effect::Read, Effect::Private)
        );
        assert_eq!(
            (effect("add_user"), effect("new_code")),
            (Effect::People, Effect::People)
        );
    }

    #[test]
    fn the_table_has_the_16_events_of_m2_and_m3_the_6_of_the_p2p_cut_and_the_2_for_inviting_each_once() {
        assert_eq!(EVENTS.len(), 24);
        assert_eq!(EVENTS.iter().collect::<HashSet<_>>().len(), EVENTS.len());
        for dropped in ["branch", "split", "join", "restore_proposed", "stale"] {
            assert!(!EVENTS.contains(&dropped), "{dropped} is not an event of protocol 4");
        }
    }

    #[test]
    fn every_effect_has_its_name_on_the_wire() {
        let names: Vec<_> = [
            Effect::Read,
            Effect::View,
            Effect::Command,
            Effect::Print,
            Effect::History,
            Effect::Shared,
            Effect::People,
            Effect::Private,
        ]
        .into_iter()
        .map(Effect::name)
        .collect();
        assert_eq!(
            names,
            [
                "read", "view", "command", "print", "history", "shared", "people", "private"
            ]
        );
    }
}
