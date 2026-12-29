//! The macros. They only walk through the fields; what each kind of field does is a function in `steps`.

/// Declares a type for what an element holds: its fields, and from them its reader and its writer.
///
/// ```
/// use claudia_office_package::{Namespace, xml_choice, xml_type, xml_value};
///
/// const N: Namespace = Namespace::new("n", "urn:notes");
///
/// xml_value! {
///     /// How urgent a note is.
///     pub enum Urgency { High = "high", Low = "low" | "none" }
/// }
/// xml_type! {
///     /// A stretch of words.
///     pub struct Words {
///         /// The words.
///         text value: String,
///     }
/// }
/// xml_choice! {
///     /// What a note is made of.
///     pub enum NoteItem {
///         /// Words.
///         element Words(Words) = N "words",
///     }
/// }
/// xml_type! {
///     /// A note.
///     pub struct Note {
///         /// How urgent it is.
///         attribute urgency: Urgency = "urgency",
///         /// Its title.
///         child title: Words = N "title",
///         /// What it says.
///         ordered items: NoteItem,
///     }
/// }
/// ```
///
/// Each field has a kind:
///
/// | Kind | What it takes | Type of the field |
/// | --- | --- | --- |
/// | `attribute` | the attribute of this name | `Option` of an [`XmlValue`](crate::XmlValue) |
/// | `child` | the one child element of this name | `Option` of an [`XmlType`](crate::XmlType) |
/// | `children` | all child elements of this name | `Vec` of an [`XmlType`](crate::XmlType) |
/// | `ordered` | all other children, in their order | `Vec` of an [`XmlChoice`](crate::XmlChoice) |
/// | `text` | the characters of an element | `Option` of an [`XmlValue`](crate::XmlValue) |
///
/// A name is a [`Namespace`](crate::Namespace) in scope and the local name, or the local name alone for one without a
/// namespace, as most attributes are.
///
/// The type gets one more field, `unread`, with everything no field took: unknown attributes and elements, values a
/// field does not know, a second child where one is declared, characters where there should be none. In a type with an
/// `ordered` field, unknown children are items of that list instead, in their place. White space where no characters
/// are declared only lays out the file and is dropped.
///
/// Elements are written in the order of the fields. A type that holds itself through a `child` needs a `Box`.
///
/// # Children without end
///
/// A type whose children repeat without end names them after `streams`, and hands them out one after the other. The
/// fields in the second braces come after them:
///
/// ```
/// # use claudia_office_package::{Namespace, xml_choice, xml_type};
/// # const N: Namespace = Namespace::new("n", "urn:notes");
/// xml_type! {
///     /// A line.
///     pub struct Line { attribute number: u32 = "number" }
/// }
/// xml_choice! {
///     /// What a list has.
///     pub enum ListItem {
///         /// A line.
///         element Line(Line) = N "line",
///     }
/// }
/// xml_type! {
///     /// A list of any length.
///     pub struct List { attribute name: String = "name" } streams ListItem { child sum: Line = N "sum" }
/// }
/// ```
///
/// It is read with [`Streaming`](crate::Streaming). A child for the first braces that comes after the first item is an
/// unknown item, as whoever took that item relied on what came before it. An unknown child before the first item is in
/// `unread`, if the first braces declare children.
#[macro_export]
macro_rules! xml_type {
    ($(#[$meta:meta])* $vis:vis struct $name:ident { $($fields:tt)* }) => {
        $crate::__xml_fields! { $(#[$meta])* $vis struct $name { $($fields)* } {} }

        impl $crate::XmlType for $name {
            fn read(element: $crate::OpenElement, xml: &mut $crate::XmlReader<'_>) -> ::std::result::Result<Self, $crate::Error> {
                $crate::declaration::read_fields(element, xml)
            }

            fn write_content(&self, xml: &mut $crate::XmlWriter<'_>) -> ::std::result::Result<(), $crate::Error> {
                $crate::declaration::XmlFields::write_before_items(self, xml)
            }
        }
    };
    ($(#[$meta:meta])* $vis:vis struct $name:ident { $($before:tt)* } streams $item:ident { $($after:tt)* }) => {
        $crate::__xml_fields! { $(#[$meta])* $vis struct $name { $($before)* } { $($after)* } }

        impl $crate::StreamedXmlType for $name {
            type Item = $item;
        }
    };
}

/// Declares the kinds of children of a list that keeps their order, for an `ordered` field or after `streams` in
/// [`xml_type!`](crate::xml_type).
///
/// A variant has a kind too: `element` for a child of a declared type; `text`, with a `String`, for characters between
/// the elements, white space included; `streamed` for a child that itself streams, which can only be an item of a
/// type that streams; and `any`, without a name, for every child element that another list knows: kinds that stand in
/// several lists are declared once. The enum gets one more variant, `Unread`, for every child that is none of these.
///
/// ```
/// # use claudia_office_package::{Namespace, xml_choice, xml_type};
/// # const N: Namespace = Namespace::new("n", "urn:notes");
/// xml_type! {
///     /// Emphasised words, which can hold others.
///     pub struct Emphasis { ordered items: MixedItem }
/// }
/// xml_choice! {
///     /// Words, some of them emphasised.
///     pub enum MixedItem {
///         /// Plain words.
///         text Text(String),
///         /// Emphasised ones.
///         element Emphasis(Emphasis) = N "em",
///     }
/// }
/// xml_choice! {
///     /// What a title holds.
///     pub enum TitleItem {
///         /// Emphasised words. The characters of the other list are none of this one.
///         any Mixed(MixedItem),
///     }
/// }
/// ```
#[macro_export]
macro_rules! xml_choice {
    ($(#[$meta:meta])* $vis:vis enum $name:ident {
        $($(#[$variant_meta:meta])* $kind:ident $variant:ident($type:ty) $(= $($namespace:ident)? $local:literal)?),*
        $(,)?
    }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq)]
        $vis enum $name {
            $($(#[$variant_meta])* $variant($crate::__xml_item_type!($kind $type)),)*
            /// A child that is none of these, or characters where the list has none.
            Unread($crate::Unread),
        }

        impl $crate::XmlChoice for $name {
            fn knows(name: &$crate::XmlName) -> bool {
                let _ = name;
                $($crate::__xml_item_knows!($kind $type, [$($($namespace)? $local)?], name);)*
                false
            }

            fn read(element: $crate::OpenElement, xml: &mut $crate::XmlReader<'_>) -> ::std::result::Result<Self, $crate::Error> {
                $($crate::__xml_item_read!($kind $type, [$($($namespace)? $local)?], $name::$variant, element, xml);)*
                $crate::declaration::steps::read_unknown(element, xml)
            }

            fn from_text(text: ::std::string::String) -> ::std::result::Result<Self, ::std::string::String> {
                let item = ::std::result::Result::Err(text);
                $(let item = $crate::__xml_item_from_text!($kind $name::$variant, item);)*
                item
            }

            fn from_unread(unread: $crate::Unread) -> Self {
                Self::Unread(unread)
            }

            fn write(&self, xml: &mut $crate::XmlWriter<'_>) -> ::std::result::Result<(), $crate::Error> {
                match self {
                    $(Self::$variant(item) => $crate::__xml_item_write!($kind [$($($namespace)? $local)?], item, xml),)*
                    Self::Unread(unread) => $crate::declaration::steps::write_unread_item(unread, xml),
                }
            }

            fn write_end(&self, xml: &mut $crate::XmlWriter<'_>) -> ::std::result::Result<(), $crate::Error> {
                let _ = &xml;
                $($crate::__xml_item_write_end!($kind $name::$variant, self, xml);)*
                ::std::result::Result::Ok(())
            }

            fn copy(
                self,
                from: &mut $crate::XmlReader<'_>,
                to: &mut $crate::XmlWriter<'_>,
            ) -> ::std::result::Result<(), $crate::Error> {
                let _ = &from;
                $($crate::__xml_item_copy!($kind [$($($namespace)? $local)?], $name::$variant, self, from, to);)*
                self.write(to)
            }
        }
    };
}

/// Declares the words an attribute or the text of an element can say. A value may have several spellings; the first is
/// the one written. Any other word becomes an [`Unread`](crate::Unread).
///
/// ```
/// use claudia_office_package::{XmlValue, xml_value};
///
/// xml_value! {
///     /// Whether something holds.
///     pub enum Holds { Yes = "yes" | "1", No = "no" }
/// }
/// assert_eq!(Holds::from_xml("1"), Some(Holds::Yes));
/// assert_eq!(Holds::Yes.to_xml(), "yes");
/// assert_eq!(Holds::from_xml("perhaps"), None);
/// ```
#[macro_export]
macro_rules! xml_value {
    ($(#[$meta:meta])* $vis:vis enum $name:ident {
        $($(#[$variant_meta:meta])* $variant:ident = $written:literal $(| $also:literal)*),* $(,)?
    }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        $vis enum $name {
            $(#[doc = concat!("`", $written, "`")] $(#[$variant_meta])* $variant,)*
        }

        impl $crate::XmlValue for $name {
            fn from_xml(written: &str) -> ::std::option::Option<Self> {
                match written {
                    $($written $(| $also)* => ::std::option::Option::Some(Self::$variant),)*
                    _ => ::std::option::Option::None,
                }
            }

            fn to_xml(&self) -> ::std::borrow::Cow<'_, str> {
                ::std::borrow::Cow::Borrowed(match self {
                    $(Self::$variant => $written,)*
                })
            }
        }
    };
}

/// The struct and its [`XmlFields`](crate::declaration::XmlFields): fields before the items that stream, and after.
#[doc(hidden)]
#[macro_export]
macro_rules! __xml_fields {
    ($(#[$meta:meta])* $vis:vis struct $name:ident {
        $($(#[$field_meta:meta])* $kind:ident $field:ident: $type:ty $(= $($namespace:ident)? $local:literal)?),*
        $(,)?
    } {
        $($(#[$after_meta:meta])* $after_kind:ident $after:ident: $after_type:ty
            $(= $($after_namespace:ident)? $after_local:literal)?),*
        $(,)?
    }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Default)]
        $vis struct $name {
            $($(#[$field_meta])* pub $field: $crate::__xml_field_type!($kind $type),)*
            $($(#[$after_meta])* pub $after: $crate::__xml_field_type!($after_kind $after_type),)*
            /// What the file has here that no other field holds.
            pub unread: ::std::vec::Vec<$crate::Unread>,
        }

        impl $crate::declaration::XmlFields for $name {
            const HAS_CHILDREN_BEFORE_ITEMS: bool = false $(|| $crate::__xml_is_child!($kind))*;

            fn take_attribute(&mut self, attribute: $crate::XmlAttribute, xml: &mut $crate::XmlReader<'_>) {
                let attribute = ::std::option::Option::Some(attribute);
                $(let attribute = $crate::__xml_take_attribute!(
                    $kind [$($($namespace)? $local)?], self.$field, attribute, self.unread, xml);)*
                $(let attribute = $crate::__xml_take_attribute!(
                    $after_kind [$($($after_namespace)? $after_local)?], self.$after, attribute, self.unread, xml);)*
                $crate::declaration::steps::take_unknown_attribute(attribute, &mut self.unread, xml);
            }

            fn take_element(
                &mut self,
                element: $crate::OpenElement,
                xml: &mut $crate::XmlReader<'_>,
            ) -> ::std::result::Result<::std::option::Option<$crate::OpenElement>, $crate::Error> {
                let _ = &xml;
                let element = ::std::option::Option::Some(element);
                $(let element = $crate::__xml_take_element!(
                    $kind [$($($namespace)? $local)?], self.$field, element, xml);)*
                $(let element = $crate::__xml_take_ordered!($kind self.$field, element, xml);)*
                ::std::result::Result::Ok(element)
            }

            fn take_element_after_items(
                &mut self,
                element: $crate::OpenElement,
                xml: &mut $crate::XmlReader<'_>,
            ) -> ::std::result::Result<::std::option::Option<$crate::OpenElement>, $crate::Error> {
                let _ = &xml;
                let element = ::std::option::Option::Some(element);
                $(let element = $crate::__xml_take_element!(
                    $after_kind [$($($after_namespace)? $after_local)?], self.$after, element, xml);)*
                ::std::result::Result::Ok(element)
            }

            fn take_text(&mut self, text: ::std::string::String, xml: &mut $crate::XmlReader<'_>) -> ::std::option::Option<::std::string::String> {
                let _ = &xml;
                let text = ::std::option::Option::Some(text);
                $(let text = $crate::__xml_take_text!($kind self.$field, text, self.unread, xml);)*
                text
            }

            fn unread(&mut self) -> &mut ::std::vec::Vec<$crate::Unread> {
                &mut self.unread
            }

            fn write_before_items(&self, xml: &mut $crate::XmlWriter<'_>) -> ::std::result::Result<(), $crate::Error> {
                $($crate::__xml_write_attribute!($kind [$($($namespace)? $local)?], self.$field, xml);)*
                $($crate::__xml_write_attribute!(
                    $after_kind [$($($after_namespace)? $after_local)?], self.$after, xml);)*
                $crate::declaration::steps::write_unread(&self.unread, xml)?;
                $($crate::__xml_write_children!($kind [$($($namespace)? $local)?], self.$field, xml);)*
                ::std::result::Result::Ok(())
            }

            fn write_after_items(&self, xml: &mut $crate::XmlWriter<'_>) -> ::std::result::Result<(), $crate::Error> {
                let _ = &xml;
                $($crate::__xml_write_children!(
                    $after_kind [$($($after_namespace)? $after_local)?], self.$after, xml);)*
                ::std::result::Result::Ok(())
            }
        }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __xml_field_type {
    (attribute $type:ty) => { ::std::option::Option<$type> };
    (child $type:ty) => { ::std::option::Option<$type> };
    (children $type:ty) => { ::std::vec::Vec<$type> };
    (ordered $type:ty) => { ::std::vec::Vec<$type> };
    (text $type:ty) => { ::std::option::Option<$type> };
    ($kind:ident $type:ty) => {
        compile_error!(concat!("`", stringify!($kind), "` is no kind of field: attribute, child, children, ordered, text"))
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __xml_is_child {
    (child) => {
        true
    };
    (children) => {
        true
    };
    ($kind:ident) => {
        false
    };
}

/// The name a field or variant is declared with.
#[doc(hidden)]
#[macro_export]
macro_rules! __xml_name {
    ([$namespace:ident $local:literal]) => {
        (&$namespace, $local)
    };
    ([$local:literal]) => {
        (&$crate::Namespace::NONE, $local)
    };
    ([]) => {
        compile_error!("this kind needs a name: `= NAMESPACE \"name\"`")
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __xml_take_attribute {
    (attribute $name:tt, $field:expr, $attribute:ident, $unread:expr, $xml:ident) => {
        $crate::declaration::steps::take_attribute(
            &mut $field,
            $crate::__xml_name!($name),
            $attribute,
            &mut $unread,
            $xml,
        )
    };
    ($kind:ident $name:tt, $field:expr, $attribute:ident, $unread:expr, $xml:ident) => {
        $attribute
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __xml_take_element {
    (child $name:tt, $field:expr, $element:ident, $xml:ident) => {
        $crate::declaration::steps::take_child(&mut $field, $crate::__xml_name!($name), $element, $xml)?
    };
    (children $name:tt, $field:expr, $element:ident, $xml:ident) => {
        $crate::declaration::steps::take_children(&mut $field, $crate::__xml_name!($name), $element, $xml)?
    };
    ($kind:ident $name:tt, $field:expr, $element:ident, $xml:ident) => {
        $element
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __xml_take_ordered {
    (ordered $field:expr, $element:ident, $xml:ident) => {
        $crate::declaration::steps::take_ordered(&mut $field, $element, $xml)?
    };
    ($kind:ident $field:expr, $element:ident, $xml:ident) => {
        $element
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __xml_take_text {
    (text $field:expr, $text:ident, $unread:expr, $xml:ident) => {
        $crate::declaration::steps::take_text(&mut $field, $text, &mut $unread, $xml)
    };
    (ordered $field:expr, $text:ident, $unread:expr, $xml:ident) => {
        $crate::declaration::steps::take_ordered_text(&mut $field, $text, $xml)
    };
    ($kind:ident $field:expr, $text:ident, $unread:expr, $xml:ident) => {
        $text
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __xml_write_attribute {
    (attribute $name:tt, $field:expr, $xml:ident) => {
        $crate::declaration::steps::write_attribute($field.as_ref(), $crate::__xml_name!($name), $xml)?;
    };
    ($kind:ident $name:tt, $field:expr, $xml:ident) => {};
}

#[doc(hidden)]
#[macro_export]
macro_rules! __xml_write_children {
    (child $name:tt, $field:expr, $xml:ident) => {
        $crate::declaration::steps::write_elements($field.iter(), $crate::__xml_name!($name), $xml)?;
    };
    (children $name:tt, $field:expr, $xml:ident) => {
        $crate::declaration::steps::write_elements($field.iter(), $crate::__xml_name!($name), $xml)?;
    };
    (ordered $name:tt, $field:expr, $xml:ident) => {
        $crate::declaration::steps::write_ordered(&$field, $xml)?;
    };
    (text $name:tt, $field:expr, $xml:ident) => {
        $crate::declaration::steps::write_text($field.as_ref(), $xml)?;
    };
    (attribute $name:tt, $field:expr, $xml:ident) => {};
}

#[doc(hidden)]
#[macro_export]
macro_rules! __xml_item_type {
    (element $type:ty) => { $type };
    (text $type:ty) => { $type };
    (streamed $type:ty) => { $crate::Streaming<$type> };
    (any $type:ty) => { $type };
    ($kind:ident $type:ty) => {
        compile_error!(concat!("`", stringify!($kind), "` is no kind of item: element, text, streamed, any"))
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __xml_item_knows {
    (text $type:ty, $name:tt, $element:ident) => {};
    (any $type:ty, $name:tt, $element:ident) => {
        if <$type as $crate::XmlChoice>::knows($element) {
            return true;
        }
    };
    ($kind:ident $type:ty, $name:tt, $element:ident) => {
        let (namespace, local) = $crate::__xml_name!($name);
        if $element.is(namespace, local) {
            return true;
        }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __xml_item_read {
    (element $type:ty, $name:tt, $variant:path, $element:ident, $xml:ident) => {
        let (namespace, local) = $crate::__xml_name!($name);
        if $element.name.is(namespace, local) {
            return <$type as $crate::XmlType>::read($element, $xml).map($variant);
        }
    };
    (streamed $type:ty, $name:tt, $variant:path, $element:ident, $xml:ident) => {
        let (namespace, local) = $crate::__xml_name!($name);
        if $element.name.is(namespace, local) {
            return ::std::result::Result::Ok($variant($crate::Streaming::begin($element, $xml)));
        }
    };
    (any $type:ty, $name:tt, $variant:path, $element:ident, $xml:ident) => {
        if <$type as $crate::XmlChoice>::knows(&$element.name) {
            return <$type as $crate::XmlChoice>::read($element, $xml).map($variant);
        }
    };
    (text $type:ty, $name:tt, $variant:path, $element:ident, $xml:ident) => {};
}

#[doc(hidden)]
#[macro_export]
macro_rules! __xml_item_from_text {
    (text $variant:path, $item:ident) => {
        $item.or_else(|text| ::std::result::Result::Ok($variant(text)))
    };
    ($kind:ident $variant:path, $item:ident) => {
        $item
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __xml_item_write {
    (element $name:tt, $item:ident, $xml:ident) => {{
        let (namespace, local) = $crate::__xml_name!($name);
        $xml.element(namespace, local, $item)
    }};
    (streamed $name:tt, $item:ident, $xml:ident) => {{
        let (namespace, local) = $crate::__xml_name!($name);
        $item.write_start(namespace, local, $xml)
    }};
    (any $name:tt, $item:ident, $xml:ident) => {
        $crate::XmlChoice::write($item, $xml)
    };
    (text $name:tt, $item:ident, $xml:ident) => {
        $xml.text($item)
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __xml_item_write_end {
    (streamed $variant:path, $self:ident, $xml:ident) => {
        if let $variant(item) = $self {
            return item.write_end($xml);
        }
    };
    (any $variant:path, $self:ident, $xml:ident) => {
        if let $variant(item) = $self {
            return $crate::XmlChoice::write_end(item, $xml);
        }
    };
    ($kind:ident $variant:path, $self:ident, $xml:ident) => {};
}

#[doc(hidden)]
#[macro_export]
macro_rules! __xml_item_copy {
    (streamed $name:tt, $variant:path, $self:ident, $from:ident, $to:ident) => {
        if let $variant(item) = $self {
            let (namespace, local) = $crate::__xml_name!($name);
            return item.copy(namespace, local, $from, $to);
        }
    };
    (any $name:tt, $variant:path, $self:ident, $from:ident, $to:ident) => {
        if let $variant(item) = $self {
            return $crate::XmlChoice::copy(item, $from, $to);
        }
    };
    ($kind:ident $name:tt, $variant:path, $self:ident, $from:ident, $to:ident) => {};
}
