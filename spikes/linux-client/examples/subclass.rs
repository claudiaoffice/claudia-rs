//! Does a GTK subclass with a layout in XML compile under `unsafe_code = "forbid"`? Nothing else is asked of it.

mod inner {
    use adw::subclass::prelude::*;
    use gtk::glib;

    #[derive(Default, gtk::CompositeTemplate)]
    #[template(string = r#"<interface><template class="TrialWindow" parent="AdwApplicationWindow">
      <property name="content"><object class="GtkLabel" id="label"/></property></template></interface>"#)]
    pub struct TrialWindow {
        #[template_child]
        pub label: gtk::TemplateChild<gtk::Label>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for TrialWindow {
        const NAME: &'static str = "TrialWindow";
        type Type = super::TrialWindow;
        type ParentType = adw::ApplicationWindow;
        fn class_init(class: &mut Self::Class) {
            class.bind_template();
        }
        fn instance_init(object: &glib::subclass::InitializingObject<Self>) {
            object.init_template();
        }
    }
    impl ObjectImpl for TrialWindow {}
    impl WidgetImpl for TrialWindow {}
    impl WindowImpl for TrialWindow {}
    impl ApplicationWindowImpl for TrialWindow {}
    impl AdwApplicationWindowImpl for TrialWindow {}
}

gtk::glib::wrapper! {
    pub struct TrialWindow(ObjectSubclass<inner::TrialWindow>)
        @extends gtk::Widget, gtk::Window, gtk::ApplicationWindow, adw::ApplicationWindow,
        @implements gtk::gio::ActionGroup, gtk::gio::ActionMap, gtk::Accessible, gtk::Buildable,
            gtk::ConstraintTarget, gtk::Native, gtk::Root, gtk::ShortcutManager;
}

fn main() {
    let _window: TrialWindow = gtk::glib::Object::new();
}
