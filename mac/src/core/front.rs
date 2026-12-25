//! Which app is in front. The phone answers that with the number of a program, and an app must not be asked for its own
//! name: one that is just starting or leaving can take ten seconds to answer, and everybody behind it waits.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use url::Url;

/// Counts as the app in front whenever no app is: on the home screen, on the lock screen and in other parts of iOS.
pub const HOME: &str = "com.apple.springboard";

/// A place on the phone. Its lists write some of them as links, and some without the folder that `/var` is in.
pub fn place(path: &str) -> PathBuf {
    let path = Url::parse(path).ok().and_then(|link| link.to_file_path().ok()).unwrap_or_else(|| path.into());
    path.strip_prefix("/private").map_or_else(|_| path.clone(), |rest| Path::new("/").join(rest))
}

/// The app that `program` belongs to, by the folder it lies in.
pub fn app_of(program: &str, folders: &HashMap<PathBuf, String>) -> String {
    place(program).parent().and_then(|folder| folders.get(folder)).cloned().unwrap_or_else(|| HOME.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_is_known_by_its_folder() {
        let folders = [("/private/var/containers/Bundle/Application/1F/Google Maps.app/", "com.google.Maps"), ("/Applications/MobileNotes.app", "com.apple.mobilenotes")];
        let folders = folders.into_iter().map(|(folder, app)| (place(folder), app.to_owned())).collect();
        assert_eq!(app_of("file:///private/var/containers/Bundle/Application/1F/Google%20Maps.app/Google%20Maps", &folders), "com.google.Maps");
        assert_eq!(app_of("/var/containers/Bundle/Application/1F/Google Maps.app/Google Maps", &folders), "com.google.Maps");
        assert_eq!(app_of("file:///Applications/MobileNotes.app/MobileNotes", &folders), "com.apple.mobilenotes");
        assert_eq!(app_of("file:///System/Library/CoreServices/SpringBoard.app/SpringBoard", &folders), HOME);
        assert_eq!(app_of("/usr/libexec/backboardd", &folders), HOME);
    }
}
