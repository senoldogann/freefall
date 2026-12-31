//! Questions about one element after another, written once. Reading a page asks the same of up to 1500 elements, and only the number of the
//! message, the process and the id differ, so these are put into a copy of the first message. The bytes are the ones `written_out` gives.

use plist::Value;

use super::archive::{self, ObjectRef, Param, Request};
use super::wire;

/// Far more than are in use at once: the root of an app and what is under it, with ids of a few lengths.
const MOST: usize = 16;

/// The messages that were written out in full, to be filled in again.
#[derive(Default)]
pub struct Templates(Vec<Template>);

impl Templates {
    /// The message with `number` that asks the phone for `request`.
    pub fn call(&mut self, number: u32, request: &Request) -> Vec<u8> {
        if let Some(call) = self.filled_in(number, request) {
            return call;
        }
        let call = written_out(number, request);
        if let Some(template) = Template::of(request, &call) {
            if self.0.len() == MOST {
                self.0.clear();
            }
            self.0.push(template);
        }
        call
    }

    fn filled_in(&self, number: u32, request: &Request) -> Option<Vec<u8>> {
        let object = element_of(request)?;
        self.0.iter().find(|template| template.fits(request, object)).map(|template| template.fill(number, object))
    }
}

struct Template {
    request: Request,
    /// The element in `request`.
    object: ObjectRef,
    call: Vec<u8>,
    id_at: usize,
    pid_at: usize,
}

impl Template {
    fn of(request: &Request, call: &[u8]) -> Option<Self> {
        let object = element_of(request)?;
        let archive = archive::encode_request(request);
        let start = call.windows(archive.len()).position(|part| part == archive)?;
        let place = |number: i128| Some(start + archive::place_of(&archive, number)?);
        Some(Self { request: request.clone(), object, call: call.to_vec(), id_at: place(object.id.into())?, pid_at: place(object.pid.into())? })
    }

    /// Whether only numbers of the same length differ. Another length would move everything behind it.
    fn fits(&self, request: &Request, object: ObjectRef) -> bool {
        let Request { kind, attribute, action, object: _, params, client } = &self.request;
        (*kind, *attribute, *action, *client) == (request.kind, request.attribute, request.action, request.client)
            && self.object.is_app == object.is_app
            && archive::width(self.object.id.into()) == archive::width(object.id.into())
            && archive::width(self.object.pid.into()) == archive::width(object.pid.into())
            && *params == request.params
    }

    fn fill(&self, number: u32, object: ObjectRef) -> Vec<u8> {
        let mut call = self.call.clone();
        call[wire::NUMBER_AT..][..4].copy_from_slice(&number.to_le_bytes());
        for (at, value) in [(self.id_at, i128::from(object.id)), (self.pid_at, i128::from(object.pid))] {
            let width = archive::width(value);
            call[at..][..width].copy_from_slice(&value.to_be_bytes()[16 - width..]);
        }
        call
    }
}

/// The element, if this is a question about its attributes that can be a template. A property list holds equal numbers only once, so an id
/// or a process that is also another number of the request makes an archive of another shape. Requests with text or places are left out:
/// they hardly come twice, and what the owner writes is not kept.
fn element_of(request: &Request) -> Option<ObjectRef> {
    let (Some(object), [(_, Param::Ints(attributes))]) = (request.object, request.params.as_slice()) else { return None };
    let others = [request.kind, request.attribute, request.action, request.client, archive::VERSION];
    let is_alone = |number: i128| !others.iter().chain(attributes).any(|other| i128::from(*other) == number);
    let (id, pid) = (i128::from(object.id), i128::from(object.pid));
    (id != pid && is_alone(id) && is_alone(pid)).then_some(object)
}

fn written_out(number: u32, request: &Request) -> Vec<u8> {
    let argument = archive::encode(Value::Data(archive::encode_request(request)));
    wire::call(number, "processDataFromHost:", &[argument], false)
}

#[cfg(test)]
mod tests {
    use super::super::archive::Data;
    use super::super::{MOST_ELEMENTS, attribute, kind};
    use super::*;

    /// Both sides of every length a number can have, and numbers that are in the request already.
    const IDS: [u64; 24] = [
        0, 1, 5, 8, 53, 127, 128, 254, 255, 256, 257, 32_767, 32_768, 65_535, 65_536, 99_999, 100_000, i32::MAX as u64, u32::MAX as u64 - 1,
        u32::MAX as u64, u32::MAX as u64 + 1, i64::MAX as u64, i64::MAX as u64 + 1, u64::MAX,
    ];
    const PIDS: [i64; 20] = [
        0, 1, 5, 127, 128, 255, 256, 32_767, 32_768, 65_535, 65_536, 100_000, i32::MAX as i64, u32::MAX as i64, u32::MAX as i64 + 1, i64::MAX, -1, -300,
        i32::MIN as i64, i64::MIN,
    ];

    fn about(pid: i64, id: u64, is_app: bool, attributes: &[i64]) -> Request {
        Request {
            kind: kind::ATTRIBUTES,
            attribute: 0,
            action: 0,
            object: Some(ObjectRef { pid, id, is_app }),
            params: vec![("attributes", Param::Ints(attributes.to_vec()))],
            client: 0,
        }
    }

    /// What the phone reads out of a message: its number, the element and the attributes.
    async fn read_back(call: &[u8]) -> (u32, Option<ObjectRef>, Data) {
        let message = wire::read(&mut &call[..]).await.expect("a message");
        assert_eq!(message.method().as_deref(), Some("processDataFromHost:"));
        let Ok(Data::Bytes(inner)) = archive::decode(&message.arguments[0]) else { panic!("no bytes") };
        let Ok(Data::Object { class, mut fields }) = archive::decode(&inner) else { panic!("not an object") };
        assert_eq!((class.as_str(), &fields["requestType"]), ("AXPTranslatorRequest", &Data::Int(kind::ATTRIBUTES.into())));
        (message.id, fields["translation"].object(), fields.remove("parameters").expect("parameters"))
    }

    /// Every template is filled in with every number that fits it, not only with the one that came after it.
    #[test]
    fn a_filled_in_message_is_the_written_out_one_to_the_byte() {
        let mut filled = 0;
        for attributes in [&attribute::ALL[..], &[8, 9], &[300, 70_000, 5_000_000_000], &[]] {
            let requests: Vec<Request> = PIDS.iter().flat_map(|pid| IDS.map(|id| about(*pid, id, false, attributes))).collect();
            let originals: Vec<Vec<u8>> = requests.iter().map(|request| written_out(u32::MAX - 7, request)).collect();
            for first in &requests {
                let mut templates = Templates::default();
                templates.call(1, first);
                for (request, original) in requests.iter().zip(&originals) {
                    if let Some(call) = templates.filled_in(u32::MAX - 7, request) {
                        assert_eq!(&call, original, "{:?} after {:?}", request.object, first.object);
                        filled += 1;
                    }
                }
            }
        }
        assert!(filled > 10_000, "only {filled} were filled in");
    }

    #[tokio::test]
    async fn a_whole_page_is_written_once_and_read_back_right() {
        let mut templates = Templates::default();
        for number in 0..MOST_ELEMENTS as u32 {
            // the ids begin where they take a byte more after 500 of them
            let request = about(4321, 65_036 + u64::from(number), number == 0, &attribute::ALL);
            let is_new = matches!(number, 0 | 1 | 500);
            assert_eq!(templates.filled_in(number, &request).is_none(), is_new, "{number}");
            let call = templates.call(number, &request);
            assert_eq!(call, written_out(number, &request));
            let (read, object, Data::Map(params)) = read_back(&call).await else { panic!("no map") };
            assert_eq!((read, object), (number, request.object));
            assert_eq!(params, [(Data::Text("attributes".into()), Data::List(attribute::ALL.map(|name| Data::Int(name.into())).to_vec()))]);
        }
        assert_eq!(templates.0.len(), 3);
    }

    #[test]
    fn apps_and_attributes_in_turns_keep_their_own_templates() {
        let mut templates = Templates::default();
        for number in 0..400 {
            let (pid, attributes) = ([77_000, 412, 91][number as usize % 3], [&attribute::ALL[..], &[8, 9]][number as usize % 2]);
            let request = about(pid, 1_000_000 + u64::from(number), number % 5 == 0, attributes);
            assert_eq!(templates.filled_in(number, &request).is_some(), templates.0.iter().any(|known| known.fits(&request, request.object.expect("an element"))));
            assert_eq!(templates.call(number, &request), written_out(number, &request));
        }
        assert_eq!(templates.0.len(), 3 * 2 * 2);
    }

    #[test]
    fn a_number_that_is_in_the_request_twice_is_written_out() {
        let mut templates = Templates::default();
        templates.call(1, &about(200, 201, false, &attribute::ALL));
        assert!(templates.filled_in(2, &about(202, 203, false, &attribute::ALL)).is_some());
        // the kind, no attribute, an attribute, the process itself
        for (pid, id) in [(202, 5), (202, 0), (202, 53), (202, 202), (5, 202), (0, 202), (53, 202)] {
            let request = about(pid, id, false, &attribute::ALL);
            assert!(templates.filled_in(2, &request).is_none(), "{pid} {id}");
            assert_eq!(templates.call(2, &request), written_out(2, &request));
        }
        assert_eq!(templates.0.len(), 1);
    }

    #[test]
    fn other_requests_are_written_out_and_not_kept() {
        let mut templates = Templates::default();
        let element = about(200, 201, false, &attribute::ALL);
        for request in [
            Request { params: vec![("value", Param::Text("ağrı".into()))], ..element.clone() },
            Request { params: vec![("pid", Param::Int(200))], object: None, ..element.clone() },
            Request { params: vec![("point", Param::Point(1.0, 2.5)), ("displayId", Param::Int(0))], object: None, ..element.clone() },
            Request { params: Vec::new(), ..element.clone() },
            Request { object: None, ..element },
        ] {
            assert_eq!(templates.call(9, &request), written_out(9, &request));
        }
        assert!(templates.0.is_empty());
    }

    #[test]
    fn templates_do_not_pile_up() {
        let mut templates = Templates::default();
        for attribute in 1_000..1_100 {
            let request = about(200, 201, false, &[attribute]);
            assert_eq!(templates.call(1, &request), written_out(1, &request));
            assert!(templates.0.len() <= MOST && templates.filled_in(2, &request).is_some());
        }
    }
}
