//! The fields of forms that a program draws over a text. They stand in a list before it, and the text has their places
//! ([`Shape::Control`](crate::Shape)).

use std::collections::BTreeMap;

use claudia_office_package::{xml_choice, xml_type};

use super::paragraph::Paragraph;
use crate::namespaces::{FORM, TEXT, XML};

xml_type! {
    /// All forms of a text, a sheet or a slide.
    pub struct Forms {
        /// Each of them.
        children forms: Form = FORM "form",
    }
}
xml_type! {
    /// A form.
    pub struct Form {
        /// Its fields and the forms within it, in order.
        ordered items: FormItem,
    }
}
xml_choice! {
    /// What a form is made of.
    pub enum FormItem {
        /// A form within it.
        element Form(Form) = FORM "form",
        /// A field.
        any Control(FormControl),
    }
}
xml_choice! {
    /// A field of a form.
    pub enum FormControl {
        /// A line of words.
        element Words(Box<ControlContent>) = FORM "text",
        /// Several lines of words.
        element LongWords(Box<ControlContent>) = FORM "textarea",
        /// A password, which nobody sees.
        element Password(Box<ControlContent>) = FORM "password",
        /// The name of a file.
        element File(Box<ControlContent>) = FORM "file",
        /// Words of a certain form.
        element FormattedWords(Box<ControlContent>) = FORM "formatted-text",
        /// A number.
        element Number(Box<ControlContent>) = FORM "number",
        /// A date.
        element Date(Box<ControlContent>) = FORM "date",
        /// A time.
        element Time(Box<ControlContent>) = FORM "time",
        /// Words beside another field.
        element Label(Box<ControlContent>) = FORM "fixed-text",
        /// A list to choose from, in which something else can be written too.
        element ComboBox(Box<ControlContent>) = FORM "combobox",
        /// A list to choose from.
        element ListBox(Box<ControlContent>) = FORM "listbox",
        /// A button.
        element Button(Box<ControlContent>) = FORM "button",
        /// A button with a picture.
        element ImageButton(Box<ControlContent>) = FORM "image",
        /// A box to tick.
        element CheckBox(Box<ControlContent>) = FORM "checkbox",
        /// One of several boxes, of which one is ticked.
        element RadioButton(Box<ControlContent>) = FORM "radio",
        /// A frame around others.
        element Frame(Box<ControlContent>) = FORM "frame",
        /// A picture.
        element Picture(Box<ControlContent>) = FORM "image-frame",
        /// A value that nobody sees.
        element Hidden(Box<ControlContent>) = FORM "hidden",
        /// A table of a database.
        element Grid(Box<ControlContent>) = FORM "grid",
        /// A slider.
        element ValueRange(Box<ControlContent>) = FORM "value-range",
        /// Something that only one program knows.
        element Generic(Box<ControlContent>) = FORM "generic-control",
    }
}
xml_type! {
    /// What is known of a field of a form. How it looks and what it does is `unread`.
    pub struct ControlContent {
        /// The name by which its place in the text finds it.
        attribute id: String = XML "id",
        /// The same, as older programs look for it.
        attribute old_id: String = FORM "id",
        /// Its name.
        attribute name: String = FORM "name",
        /// The words on it.
        attribute label: String = FORM "label",
        /// What stood in it at first.
        attribute value: String = FORM "value",
        /// What somebody put in.
        attribute current_value: String = FORM "current-value",
        /// Whether it was ticked at first.
        attribute state: String = FORM "state",
        /// Whether it is ticked now: `checked`, `unchecked` or `unknown`.
        attribute current_state: String = FORM "current-state",
        /// Of one of several boxes, whether it is the one that is ticked now.
        attribute is_chosen: bool = FORM "current-selected",
        /// Whether it was at first.
        attribute is_chosen_at_first: bool = FORM "selected",
        /// The entries of a list to choose from.
        children options: ControlOption = FORM "option",
        /// The entries of a list in which something else can be written too.
        children suggestions: ControlOption = FORM "item",
        /// Several lines of words, each with a look of its own.
        children paragraphs: Paragraph = TEXT "p",
    }
}
xml_type! {
    /// An entry of a list to choose from.
    pub struct ControlOption {
        /// Its words.
        attribute label: String = FORM "label",
        /// Whether it is chosen now.
        attribute is_chosen: bool = FORM "current-selected",
        /// Whether it was chosen at first. Programs write only this as long as nobody chose another.
        attribute is_chosen_at_first: bool = FORM "selected",
    }
}

impl Forms {
    /// All fields by the names with which their places in the text find them.
    #[must_use]
    pub fn controls(&self) -> BTreeMap<&str, &FormControl> {
        let mut controls = BTreeMap::new();
        self.forms.iter().for_each(|form| form.collect(&mut controls));
        controls
    }
}

impl Form {
    fn collect<'f>(&'f self, controls: &mut BTreeMap<&'f str, &'f FormControl>) {
        for item in &self.items {
            match item {
                FormItem::Form(form) => form.collect(controls),
                FormItem::Control(control) => {
                    let names = control
                        .content()
                        .into_iter()
                        .flat_map(|content| [&content.id, &content.old_id]);
                    controls.extend(names.flatten().map(|name| (name.as_str(), control)));
                }
                FormItem::Unread(_) => {}
            }
        }
    }
}

impl FormControl {
    /// What is known of it, whichever field it is. `None` for something unknown, which no list reads as a field.
    #[must_use]
    pub fn content(&self) -> Option<&ControlContent> {
        match self {
            Self::Words(content)
            | Self::LongWords(content)
            | Self::Password(content)
            | Self::File(content)
            | Self::FormattedWords(content)
            | Self::Number(content)
            | Self::Date(content)
            | Self::Time(content)
            | Self::Label(content)
            | Self::ComboBox(content)
            | Self::ListBox(content)
            | Self::Button(content)
            | Self::ImageButton(content)
            | Self::CheckBox(content)
            | Self::RadioButton(content)
            | Self::Frame(content)
            | Self::Picture(content)
            | Self::Hidden(content)
            | Self::Grid(content)
            | Self::ValueRange(content)
            | Self::Generic(content) => Some(content),
            Self::Unread(_) => None,
        }
    }
}
