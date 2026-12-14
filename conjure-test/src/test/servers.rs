// Copyright 2019 Palantir Technologies, Inc.
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
// http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.
#![allow(clippy::disallowed_names)]

use self::test_service::AsyncTestServiceEndpoints;
use self::test_service::LocalAsyncTestService;
use self::test_service::LocalAsyncTestServiceEndpoints;
use crate::test::RemoteBody;
use crate::types::endpoints::*;
use crate::types::objects::*;
use conjure_error::{Error, ErrorCode, ErrorKind};
use conjure_http::server::{
    AsyncEndpoint, AsyncResponseBody, AsyncService, AsyncWriteBody, ConjureRuntime,
    DeserializeRequest, Endpoint, EndpointMetadata, FromStrOptionDecoder, FromStrSeqDecoder,
    LocalAsyncEndpoint, LocalAsyncResponseBody, LocalAsyncService, LocalAsyncWriteBody,
    PathSegment, RequestContext, ResponseBody, SerializeResponse, Service, StdResponseSerializer,
    WriteBody,
};
use conjure_http::{PathParams, SafeParams};
use conjure_macros::{conjure_endpoints, endpoint};
use conjure_object::{Any, BearerToken, ResourceIdentifier};
use futures::executor;
use http::{Extensions, HeaderMap, Request, Response, Uri};
use mockall::mock;
use mockall::predicate::eq;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::pin::Pin;
use std::sync::Arc;

macro_rules! test_service_handler {
    ($(
        fn $fn_name:ident(&self $(, $arg_name:ident : $arg_type:ty)*) -> Result<$ret_type:ty, Error>;
    )*) => {
        #[derive(Clone)]
        struct TestServiceHandler {
            $(
                $fn_name: Option<Arc<dyn Fn($($arg_type),*) -> Result<$ret_type, Error> + Sync + Send>>,
            )*
        }

        impl TestServiceHandler {
            fn new() -> TestServiceHandler {
                TestServiceHandler {
                    $($fn_name: None,)*
                }
            }

            $(
                #[allow(dead_code)]
                fn $fn_name<F>(mut self, f: F) -> TestServiceHandler
                where
                    F: Fn($($arg_type),*) -> Result<$ret_type, Error> + 'static + Sync + Send,
                {
                    self.$fn_name = Some(Arc::new(f));
                    self
                }
            )*
        }

        impl TestService<RemoteBody, Vec<u8>> for TestServiceHandler {
            type StreamingResponseBody = StreamingBody;
            type OptionalStreamingResponseBody = StreamingBody;
            type StreamingAliasResponseBody = StreamingBody;
            type OptionalStreamingAliasResponseBody = StreamingBody;

            $(
                fn $fn_name(&self $(, $arg_name: $arg_type)*) -> Result<$ret_type, Error> {
                    self.$fn_name.as_ref().unwrap()($($arg_name),*)
                }
            )*
        }

        impl AsyncTestService<RemoteBody, Vec<u8>> for TestServiceHandler {
            type StreamingResponseBody = StreamingBody;
            type OptionalStreamingResponseBody = StreamingBody;
            type StreamingAliasResponseBody = StreamingBody;
            type OptionalStreamingAliasResponseBody = StreamingBody;

            $(
                async fn $fn_name(
                    &self
                    $(, $arg_name: $arg_type)*
                ) -> Result<$ret_type, Error> {
                    self.$fn_name.as_ref().unwrap()($($arg_name),*)
                }
            )*
        }

        impl LocalAsyncTestService<RemoteBody, Vec<u8>> for TestServiceHandler {
            type StreamingResponseBody = StreamingBody;
            type OptionalStreamingResponseBody = StreamingBody;
            type StreamingAliasResponseBody = StreamingBody;
            type OptionalStreamingAliasResponseBody = StreamingBody;

            $(
                async fn $fn_name(
                    &self
                    $(, $arg_name: $arg_type)*
                ) -> Result<$ret_type, Error> {
                    self.$fn_name.as_ref().unwrap()($($arg_name),*)
                }
            )*
        }
    }
}

test_service_handler! {
    fn query_params(
        &self,
        normal: String,
        optional: Option<i32>,
        list: Vec<i32>,
        set: BTreeSet<bool>
    ) -> Result<(), Error>;

    fn alias_query_params(
        &self,
        optional: OptionalAliasAlias,
        list: ListAliasAlias,
        set: SetAliasAlias
    ) -> Result<(), Error>;

    fn path_params(&self, foo: String, bar: bool, baz: ResourceIdentifier) -> Result<(), Error>;

    fn headers(&self, foo: String, bar: Option<i32>) -> Result<(), Error>;

    fn alias_headers(&self, bar: OptionalAliasAlias) -> Result<(), Error>;

    fn empty_request(&self) -> Result<(), Error>;

    fn json_request(&self, body: String) -> Result<(), Error>;

    fn optional_json_request(&self, body: Option<String>) -> Result<(), Error>;

    fn optional_alias_request(&self, body: OptionalAlias) -> Result<(), Error>;

    fn streaming_request(&self, body: RemoteBody) -> Result<(), Error>;

    fn streaming_alias_request(&self, body: RemoteBody) -> Result<(), Error>;

    fn json_response(&self) -> Result<String, Error>;

    fn optional_json_response(&self) -> Result<Option<String>, Error>;

    fn list_json_response(&self) -> Result<Vec<String>, Error>;

    fn set_json_response(&self) -> Result<BTreeSet<String>, Error>;

    fn map_json_response(&self) -> Result<BTreeMap<String, String>, Error>;

    fn streaming_response(&self) -> Result<StreamingBody, Error>;

    fn optional_streaming_response(&self) -> Result<Option<StreamingBody>, Error>;

    fn streaming_alias_response(&self) -> Result<StreamingBody, Error>;

    fn optional_streaming_alias_response(&self) -> Result<Option<StreamingBody>, Error>;

    fn header_auth(&self, auth: BearerToken) -> Result<(), Error>;

    fn cookie_auth(&self, auth: BearerToken) -> Result<(), Error>;

    fn safe_params(
        &self,
        safe_path: String,
        unsafe_path: String,
        safe_query: String,
        unsafe_query: String,
        safe_header: SafeStringAlias,
        unsafe_header: UnsafeStringAlias
    ) -> Result<(), Error>;

    fn deprecated(&self) -> Result<(), Error>;

    fn context(&self, arg: Option<String>, request_context: RequestContext<'_>) -> Result<(), Error>;

    fn context_no_args(&self, request_context: RequestContext<'_>) -> Result<(), Error>;

    fn small_request_body(&self, body: String) -> Result<(), Error>;

    fn external_header_and_query(&self, auth_: BearerToken, secret: String, rid: ResourceIdentifier) -> Result<(), Error>;

    fn any_request(&self, body: Any) -> Result<(), Error>;

    fn any_response(&self) -> Result<Any, Error>;

    fn list_any_response(&self) -> Result<Vec<Any>, Error>;

    fn optional_any_response(&self) -> Result<Option<Any>, Error>;

    fn map_any_response(&self) -> Result<BTreeMap<String, Any>, Error>;

    fn alias_any_response(&self) -> Result<AnyAlias, Error>;

    fn list_any_request(&self, body: Vec<Any>) -> Result<(), Error>;

    fn optional_any_request(&self, body: Option<Any>) -> Result<(), Error>;
}

impl TestServiceHandler {
    fn call(
        self,
    ) -> Call<(
        TestServiceEndpoints<TestServiceHandler>,
        AsyncTestServiceEndpoints<TestServiceHandler>,
        LocalAsyncTestServiceEndpoints<TestServiceHandler>,
    )> {
        Call::new((
            TestServiceEndpoints::new(self.clone()),
            AsyncTestServiceEndpoints::new(self.clone()),
            LocalAsyncTestServiceEndpoints::new(self),
        ))
    }
}

struct Call<T> {
    service: T,
    uri: Uri,
    path_params: PathParams,
    headers: HeaderMap,
    body: Vec<u8>,
    safe_params: SafeParams,
    response: Result<TestBody, ErrorCode>,
}

impl<T> Call<T> {
    fn new(service: T) -> Self {
        Call {
            service,
            uri: Uri::default(),
            path_params: PathParams::new(),
            headers: HeaderMap::new(),
            body: vec![],
            safe_params: SafeParams::new(),
            response: Ok(TestBody::Empty),
        }
    }

    fn uri(mut self, uri: &str) -> Self {
        self.uri = uri.parse().unwrap();
        self
    }

    fn path_param(mut self, key: &str, value: &str) -> Self {
        self.path_params.insert(key, value);
        self
    }

    fn header(mut self, key: &'static str, value: &str) -> Self {
        self.headers.insert(key, value.parse().unwrap());
        self
    }

    fn body(mut self, body: &[u8]) -> Self {
        self.body = body.to_vec();
        self
    }

    fn response(mut self, response: TestBody) -> Self {
        self.response = Ok(response);
        self
    }

    fn error(mut self, error_code: ErrorCode) -> Self {
        self.response = Err(error_code);
        self
    }

    fn safe_param<V>(mut self, name: &'static str, value: V) -> Self
    where
        V: Serialize,
    {
        self.safe_params.insert(name, &value);
        self
    }
}

impl<T, U, V> Call<(T, U, V)>
where
    T: Service<RemoteBody, Vec<u8>>,
    U: AsyncService<RemoteBody, Vec<u8>>,
    V: LocalAsyncService<RemoteBody, Vec<u8>>,
{
    fn send(self, name: &str) {
        let call = Call {
            service: self.service.0,
            uri: self.uri,
            path_params: self.path_params,
            headers: self.headers,
            body: self.body,
            safe_params: self.safe_params,
            response: self.response,
        };
        call.send_sync(name);

        let call = Call {
            service: self.service.1,
            uri: call.uri,
            path_params: call.path_params,
            headers: call.headers,
            body: call.body,
            safe_params: call.safe_params,
            response: call.response,
        };
        executor::block_on(call.send_async(name));

        let call = Call {
            service: self.service.2,
            uri: call.uri,
            path_params: call.path_params,
            headers: call.headers,
            body: call.body,
            safe_params: call.safe_params,
            response: call.response,
        };
        executor::block_on(call.send_local_async(name));
    }
}

impl<T> Call<T>
where
    T: Service<RemoteBody, Vec<u8>>,
{
    fn send_sync(&self, name: &str) {
        let endpoint = Service::endpoints(&self.service, &Arc::new(ConjureRuntime::new()))
            .into_iter()
            .find(|e| e.name() == name)
            .unwrap();

        let mut request = Request::new(RemoteBody(self.body.clone()));
        *request.uri_mut() = self.uri.clone();
        *request.headers_mut() = self.headers.clone();

        request.extensions_mut().insert(self.path_params.clone());

        let mut extensions = Extensions::new();
        let response = endpoint.handle(request, &mut extensions);
        assert_eq!(
            self.safe_params,
            extensions.remove::<SafeParams>().unwrap_or_default()
        );
        match (response, &self.response) {
            (Ok(response), Ok(expected)) => {
                let smile = is_smile(&response);
                let body = match response.into_body() {
                    ResponseBody::Empty => TestBody::Empty,
                    ResponseBody::Fixed(bytes) if smile => TestBody::Smile(bytes.to_vec()),
                    ResponseBody::Fixed(bytes) => {
                        TestBody::Json(String::from_utf8(bytes.to_vec()).unwrap())
                    }
                    ResponseBody::Streaming(body) => {
                        let mut buf = vec![];
                        body.write_body(&mut buf).unwrap();
                        TestBody::Streaming(buf)
                    }
                };
                assert_eq!(*expected, body);
            }
            (Err(response), Err(expected)) => match response.kind() {
                ErrorKind::Service(e) => assert_eq!(e.error_code(), expected),
                _ => panic!("expected service error"),
            },
            (Ok(_), Err(_)) => panic!("expected error, got success"),
            (Err(_), Ok(_)) => panic!("expected success, got error"),
        }
    }
}

impl<T> Call<T>
where
    T: AsyncService<RemoteBody, Vec<u8>>,
{
    async fn send_async(&self, name: &str) {
        let endpoint = AsyncService::endpoints(&self.service, &Arc::new(ConjureRuntime::new()))
            .into_iter()
            .find(|e| e.name() == name)
            .unwrap();

        let mut request = Request::new(RemoteBody(self.body.clone()));
        *request.uri_mut() = self.uri.clone();
        *request.headers_mut() = self.headers.clone();
        request.extensions_mut().insert(self.path_params.clone());

        let mut extensions = Extensions::new();
        let response = endpoint.handle(request, &mut extensions).await;
        assert_eq!(
            self.safe_params,
            extensions.remove::<SafeParams>().unwrap_or_default()
        );
        match (response, &self.response) {
            (Ok(response), Ok(expected)) => {
                let smile = is_smile(&response);
                let body = match response.into_body() {
                    AsyncResponseBody::Empty => TestBody::Empty,
                    AsyncResponseBody::Fixed(bytes) if smile => TestBody::Smile(bytes.to_vec()),
                    AsyncResponseBody::Fixed(bytes) => {
                        TestBody::Json(String::from_utf8(bytes.to_vec()).unwrap())
                    }
                    AsyncResponseBody::Streaming(body) => {
                        let mut buf = vec![];
                        body.write_body(Pin::new(&mut buf)).await.unwrap();
                        TestBody::Streaming(buf)
                    }
                };
                assert_eq!(*expected, body);
            }
            (Err(response), Err(expected)) => match response.kind() {
                ErrorKind::Service(e) => assert_eq!(e.error_code(), expected),
                _ => panic!("expected service error"),
            },
            (Ok(_), Err(_)) => panic!("expected error, got success"),
            (Err(_), Ok(_)) => panic!("expected success, got error"),
        }
    }
}

impl<T> Call<T>
where
    T: LocalAsyncService<RemoteBody, Vec<u8>>,
{
    async fn send_local_async(&self, name: &str) {
        let endpoint =
            LocalAsyncService::endpoints(&self.service, &Arc::new(ConjureRuntime::new()))
                .into_iter()
                .find(|e| e.name() == name)
                .unwrap();

        let mut request = Request::new(RemoteBody(self.body.clone()));
        *request.uri_mut() = self.uri.clone();
        *request.headers_mut() = self.headers.clone();
        request.extensions_mut().insert(self.path_params.clone());

        let mut extensions = Extensions::new();
        let response = endpoint.handle(request, &mut extensions).await;
        assert_eq!(
            self.safe_params,
            extensions.remove::<SafeParams>().unwrap_or_default()
        );
        match (response, &self.response) {
            (Ok(response), Ok(expected)) => {
                let smile = is_smile(&response);
                let body = match response.into_body() {
                    LocalAsyncResponseBody::Empty => TestBody::Empty,
                    LocalAsyncResponseBody::Fixed(bytes) if smile => {
                        TestBody::Smile(bytes.to_vec())
                    }
                    LocalAsyncResponseBody::Fixed(bytes) => {
                        TestBody::Json(String::from_utf8(bytes.to_vec()).unwrap())
                    }
                    LocalAsyncResponseBody::Streaming(body) => {
                        let mut buf = vec![];
                        body.write_body(Pin::new(&mut buf)).await.unwrap();
                        TestBody::Streaming(buf)
                    }
                };
                assert_eq!(*expected, body);
            }
            (Err(response), Err(expected)) => match response.kind() {
                ErrorKind::Service(e) => assert_eq!(e.error_code(), expected),
                _ => panic!("expected service error"),
            },
            (Ok(_), Err(_)) => panic!("expected error, got success"),
            (Err(_), Ok(_)) => panic!("expected success, got error"),
        }
    }
}

pub fn get_endpoints<T>(
    service: &T,
    runtime: &Arc<ConjureRuntime>,
) -> Vec<Box<dyn Endpoint<RemoteBody, Vec<u8>> + Sync + Send>>
where
    T: Service<RemoteBody, Vec<u8>>,
{
    service.endpoints(runtime)
}

#[derive(PartialEq, Debug, Clone)]
struct StreamingBody(Vec<u8>);

impl WriteBody<Vec<u8>> for StreamingBody {
    fn write_body(self: Box<Self>, w: &mut Vec<u8>) -> Result<(), Error> {
        w.extend_from_slice(&self.0);
        Ok(())
    }
}

impl AsyncWriteBody<Vec<u8>> for StreamingBody {
    async fn write_body(self, mut w: Pin<&mut Vec<u8>>) -> Result<(), Error> {
        w.extend_from_slice(&self.0);
        Ok(())
    }
}

impl LocalAsyncWriteBody<Vec<u8>> for StreamingBody {
    async fn write_body(self, mut w: Pin<&mut Vec<u8>>) -> Result<(), Error> {
        w.extend_from_slice(&self.0);
        Ok(())
    }
}

#[derive(PartialEq, Debug, Clone)]
enum TestBody {
    Empty,
    Json(String),
    Smile(Vec<u8>),
    Streaming(Vec<u8>),
}

fn is_smile<B>(response: &Response<B>) -> bool {
    response
        .headers()
        .get(http::header::CONTENT_TYPE)
        .is_some_and(|v| v == "application/x-jackson-smile")
}

#[test]
fn query_params() {
    TestServiceHandler::new()
        .query_params(|normal, optional, list, set| {
            assert_eq!(normal, "hello world");
            assert_eq!(optional, Some(2));
            assert_eq!(list, vec![1, 2]);
            let mut expected = BTreeSet::new();
            expected.insert(false);
            assert_eq!(set, expected);
            Ok(())
        })
        .call()
        .uri("/test/queryParams?normal=hello%20world&custom=2&list=1&list=2&set=false")
        .send("queryParams");

    TestServiceHandler::new()
        .query_params(|normal, optional, list, set| {
            assert_eq!(normal, "hello world");
            assert_eq!(optional, None);
            assert_eq!(list, Vec::<i32>::new());
            assert_eq!(set, BTreeSet::new());
            Ok(())
        })
        .call()
        .uri("/test/queryParams?normal=hello%20world")
        .send("queryParams");
}

#[test]
fn alias_query_params() {
    TestServiceHandler::new()
        .alias_query_params(|optional, list, set| {
            assert_eq!(optional, OptionalAliasAlias(OptionalAlias(Some(2))));
            assert_eq!(list, ListAliasAlias(ListAlias(vec![1, 2])));
            let mut expected = BTreeSet::new();
            expected.insert(3);
            assert_eq!(set, SetAliasAlias(SetAlias(expected)));
            Ok(())
        })
        .call()
        .uri("/test/aliasQueryParams?optional=2&list=1&list=2&set=3")
        .send("aliasQueryParams");

    TestServiceHandler::new()
        .alias_query_params(|optional, list, set| {
            assert_eq!(optional, OptionalAliasAlias(OptionalAlias(None)));
            assert_eq!(list, ListAliasAlias(ListAlias(vec![])));
            assert_eq!(set, SetAliasAlias(SetAlias(BTreeSet::new())));
            Ok(())
        })
        .call()
        .send("aliasQueryParams");
}

#[test]
fn path_params() {
    TestServiceHandler::new()
        .path_params(|foo, bar, baz| {
            assert_eq!(foo, "hello world");
            assert!(bar);
            assert_eq!(
                baz,
                ResourceIdentifier::new("ri.conjure.main.test.foo").unwrap()
            );
            Ok(())
        })
        .call()
        .path_param("foo", "hello%20world")
        .path_param("bar", "true")
        .path_param("baz", "ri.conjure.main.test.foo")
        .send("pathParams");
}

#[test]
fn headers() {
    TestServiceHandler::new()
        .headers(|foo, bar| {
            assert_eq!(foo, "hello world");
            assert_eq!(bar, Some(2));
            Ok(())
        })
        .call()
        .header("Some-Custom-Header", "hello world")
        .header("Some-Optional-Header", "2")
        .send("headers");

    TestServiceHandler::new()
        .headers(|foo, bar| {
            assert_eq!(foo, "hello world");
            assert_eq!(bar, None);
            Ok(())
        })
        .call()
        .header("Some-Custom-Header", "hello world")
        .send("headers");
}

#[test]
fn alias_headers() {
    TestServiceHandler::new()
        .alias_headers(|bar| {
            assert_eq!(bar, OptionalAliasAlias(OptionalAlias(Some(2))));
            Ok(())
        })
        .call()
        .header("Some-Optional-Header", "2")
        .send("aliasHeaders");

    TestServiceHandler::new()
        .alias_headers(|bar| {
            assert_eq!(bar, OptionalAliasAlias(OptionalAlias(None)));
            Ok(())
        })
        .call()
        .send("aliasHeaders");
}

#[test]
fn empty_request() {
    TestServiceHandler::new()
        .empty_request(|| Ok(()))
        .call()
        .send("emptyRequest");
}

#[test]
fn json_request() {
    TestServiceHandler::new()
        .json_request(|body| {
            assert_eq!(body, "hello world");
            Ok(())
        })
        .call()
        .body(br#""hello world""#)
        .header("Content-Type", "application/json")
        .send("jsonRequest");
}

#[test]
fn optional_json_request() {
    TestServiceHandler::new()
        .optional_json_request(|body| {
            assert_eq!(body, Some("hello world".to_string()));
            Ok(())
        })
        .call()
        .header("Content-Type", "application/json")
        .body(br#""hello world""#)
        .send("optionalJsonRequest");

    TestServiceHandler::new()
        .optional_json_request(|body| {
            assert_eq!(body, None);
            Ok(())
        })
        .call()
        .header("Content-Type", "application/json")
        .body(b"null")
        .send("optionalJsonRequest");

    TestServiceHandler::new()
        .optional_json_request(|body| {
            assert_eq!(body, None);
            Ok(())
        })
        .call()
        .send("optionalJsonRequest");
}

#[test]
fn optional_alias_request() {
    TestServiceHandler::new()
        .optional_alias_request(|body| {
            assert_eq!(body, OptionalAlias(Some(5)));
            Ok(())
        })
        .call()
        .header("Content-Type", "application/json")
        .body(b"5")
        .send("optionalAliasRequest");

    TestServiceHandler::new()
        .optional_alias_request(|body| {
            assert_eq!(body, OptionalAlias(None));
            Ok(())
        })
        .call()
        .header("Content-Type", "application/json")
        .body(b"null")
        .send("optionalAliasRequest");

    TestServiceHandler::new()
        .optional_alias_request(|body| {
            assert_eq!(body, OptionalAlias(None));
            Ok(())
        })
        .call()
        .send("optionalAliasRequest");
}

#[test]
fn smile_request() {
    TestServiceHandler::new()
        .json_request(|body| {
            assert_eq!(body, "hello world");
            Ok(())
        })
        .call()
        .body(b":)\n\x05Jhello world")
        .header("Content-Type", "application/x-jackson-smile")
        .send("jsonRequest");
}

#[test]
fn streaming_request() {
    TestServiceHandler::new()
        .streaming_request(|body| {
            assert_eq!(body.0, [1, 2, 3, 4]);
            Ok(())
        })
        .call()
        .header("Content-Type", "application/octet-stream")
        .body(&[1, 2, 3, 4])
        .send("streamingRequest");
}

#[test]
fn streaming_alias_request() {
    TestServiceHandler::new()
        .streaming_alias_request(|body| {
            assert_eq!(body.0, [1, 2, 3, 4]);
            Ok(())
        })
        .call()
        .header("Content-Type", "application/octet-stream")
        .body(&[1, 2, 3, 4])
        .send("streamingAliasRequest");
}

#[test]
fn json_response() {
    TestServiceHandler::new()
        .json_response(|| Ok("hello world".to_string()))
        .call()
        .response(TestBody::Json(r#""hello world""#.to_string()))
        .send("jsonResponse");
}

#[test]
fn optional_json_response() {
    TestServiceHandler::new()
        .optional_json_response(|| Ok(Some("hello world".to_string())))
        .call()
        .response(TestBody::Json(r#""hello world""#.to_string()))
        .send("optionalJsonResponse");

    TestServiceHandler::new()
        .optional_json_response(|| Ok(None))
        .call()
        .send("optionalJsonResponse");
}

#[test]
fn list_json_response() {
    TestServiceHandler::new()
        .list_json_response(|| Ok(vec!["hello".to_string(), "world".to_string()]))
        .call()
        .response(TestBody::Json(r#"["hello","world"]"#.to_string()))
        .send("listJsonResponse");

    TestServiceHandler::new()
        .list_json_response(|| Ok(vec![]))
        .call()
        .send("listJsonResponse");
}

#[test]
fn set_json_response() {
    TestServiceHandler::new()
        .set_json_response(|| {
            let mut set = BTreeSet::new();
            set.insert("hello".to_string());
            set.insert("world".to_string());
            Ok(set)
        })
        .call()
        .response(TestBody::Json(r#"["hello","world"]"#.to_string()))
        .send("setJsonResponse");

    TestServiceHandler::new()
        .set_json_response(|| Ok(BTreeSet::new()))
        .call()
        .send("setJsonResponse");
}

#[test]
fn map_json_response() {
    TestServiceHandler::new()
        .map_json_response(|| {
            let mut map = BTreeMap::new();
            map.insert("hello".to_string(), "world".to_string());
            Ok(map)
        })
        .call()
        .response(TestBody::Json(r#"{"hello":"world"}"#.to_string()))
        .send("mapJsonResponse");

    TestServiceHandler::new()
        .map_json_response(|| Ok(BTreeMap::new()))
        .call()
        .send("mapJsonResponse");
}

#[test]
fn smile_response() {
    TestServiceHandler::new()
        .json_response(|| Ok("hello world".to_string()))
        .call()
        .header("Accept", "application/x-jackson-smile")
        .response(TestBody::Smile(b":)\n\x05Jhello world".to_vec()))
        .send("jsonResponse");
}

fn binary_any() -> Any {
    conjure_serde::smile::client_from_slice(b":)\n\x05\xfd\x86foobar").unwrap()
}

#[test]
fn any_request() {
    TestServiceHandler::new()
        .any_request(|body| {
            assert_eq!(body, Any::new("hello world").unwrap());
            Ok(())
        })
        .call()
        .header("Content-Type", "application/json")
        .body(br#""hello world""#)
        .send("anyRequest");
}

#[test]
fn any_response() {
    TestServiceHandler::new()
        .any_response(|| Ok(binary_any()))
        .call()
        .response(TestBody::Json(r#""Zm9vYmFy""#.to_string()))
        .send("anyResponse");

    TestServiceHandler::new()
        .any_response(|| Ok(binary_any()))
        .call()
        .header("Accept", "application/x-jackson-smile")
        .response(TestBody::Smile(
            conjure_serde::smile::to_vec("Zm9vYmFy").unwrap(),
        ))
        .send("anyResponse");
}

#[test]
fn list_any_response() {
    TestServiceHandler::new()
        .list_any_response(|| Ok(vec![binary_any(), Any::new(f64::NAN).unwrap()]))
        .call()
        .header("Accept", "application/x-jackson-smile")
        .response(TestBody::Smile(
            conjure_serde::smile::to_vec(&["Zm9vYmFy", "NaN"]).unwrap(),
        ))
        .send("listAnyResponse");

    TestServiceHandler::new()
        .list_any_response(|| Ok(vec![]))
        .call()
        .header("Accept", "application/x-jackson-smile")
        .send("listAnyResponse");
}

fn smile_body<T>(value: &T) -> TestBody
where
    T: Serialize + ?Sized,
{
    TestBody::Smile(conjure_serde::smile::to_vec(value).unwrap())
}

#[test]
fn optional_any_response() {
    TestServiceHandler::new()
        .optional_any_response(|| Ok(Some(binary_any())))
        .call()
        .header("Accept", "application/x-jackson-smile")
        .response(smile_body("Zm9vYmFy"))
        .send("optionalAnyResponse");

    TestServiceHandler::new()
        .optional_any_response(|| Ok(None))
        .call()
        .header("Accept", "application/x-jackson-smile")
        .send("optionalAnyResponse");
}

#[test]
fn map_any_response() {
    TestServiceHandler::new()
        .map_any_response(|| {
            Ok(BTreeMap::from([(
                "nan".to_string(),
                Any::new(f64::NAN).unwrap(),
            )]))
        })
        .call()
        .header("Accept", "application/x-jackson-smile")
        .response(smile_body(&BTreeMap::from([("nan", "NaN")])))
        .send("mapAnyResponse");

    TestServiceHandler::new()
        .map_any_response(|| Ok(BTreeMap::new()))
        .call()
        .header("Accept", "application/x-jackson-smile")
        .send("mapAnyResponse");
}

#[test]
fn alias_any_response() {
    TestServiceHandler::new()
        .alias_any_response(|| Ok(AnyAlias(binary_any())))
        .call()
        .header("Accept", "application/x-jackson-smile")
        .response(smile_body("Zm9vYmFy"))
        .send("aliasAnyResponse");
}

#[test]
fn list_any_request() {
    TestServiceHandler::new()
        .list_any_request(|body| {
            assert_eq!(body, vec![Any::new("Zm9vYmFy").unwrap()]);
            Ok(())
        })
        .call()
        .header("Content-Type", "application/x-jackson-smile")
        .body(&conjure_serde::smile::to_vec(&["Zm9vYmFy"]).unwrap())
        .send("listAnyRequest");
}

#[test]
fn optional_any_request() {
    TestServiceHandler::new()
        .optional_any_request(|body| {
            assert_eq!(body, None);
            Ok(())
        })
        .call()
        .send("optionalAnyRequest");
}

#[test]
fn streaming_response() {
    TestServiceHandler::new()
        .streaming_response(|| Ok(StreamingBody(vec![1, 2, 3, 4])))
        .call()
        .response(TestBody::Streaming(vec![1, 2, 3, 4]))
        .send("streamingResponse");
}

#[test]
fn optional_streaming_response() {
    TestServiceHandler::new()
        .optional_streaming_response(|| Ok(Some(StreamingBody(vec![1, 2, 3, 4]))))
        .call()
        .response(TestBody::Streaming(vec![1, 2, 3, 4]))
        .send("optionalStreamingResponse");

    TestServiceHandler::new()
        .optional_streaming_response(|| Ok(None))
        .call()
        .send("optionalStreamingResponse");
}

#[test]
fn streaming_alias_response() {
    TestServiceHandler::new()
        .streaming_alias_response(|| Ok(StreamingBody(vec![1, 2, 3, 4])))
        .call()
        .response(TestBody::Streaming(vec![1, 2, 3, 4]))
        .send("streamingAliasResponse");
}

#[test]
fn optional_streaming_alias_response() {
    TestServiceHandler::new()
        .optional_streaming_alias_response(|| Ok(Some(StreamingBody(vec![1, 2, 3, 4]))))
        .call()
        .response(TestBody::Streaming(vec![1, 2, 3, 4]))
        .send("optionalStreamingAliasResponse");

    TestServiceHandler::new()
        .optional_streaming_alias_response(|| Ok(None))
        .call()
        .send("optionalStreamingAliasResponse");
}

#[test]
fn header_auth() {
    TestServiceHandler::new()
        .header_auth(|auth| {
            assert_eq!(auth, BearerToken::new("foobar").unwrap());
            Ok(())
        })
        .call()
        .header("Authorization", "Bearer foobar")
        .send("headerAuth");
}

#[test]
fn cookie_auth() {
    TestServiceHandler::new()
        .cookie_auth(|auth| {
            assert_eq!(auth, BearerToken::new("fizzbuzz").unwrap());
            Ok(())
        })
        .call()
        .header("Cookie", "foobar=fizzbuzz")
        .send("cookieAuth");
}

#[test]
fn safe_params() {
    TestServiceHandler::new()
        .safe_params(|_, _, _, _, _, _| Ok(()))
        .call()
        .uri("/test/safeParams/foo/bar?safeQueryId=a&unsafeQueryId=b")
        .path_param("safePath", "foo")
        .path_param("unsafePath", "bar")
        .header("Safe-Header", "biz")
        .header("Unsafe-Header", "buz")
        .safe_param("safePath", "foo")
        .safe_param("safeQuery", "a")
        .safe_param("safeHeader", "biz")
        .send("safeParams");
}

#[test]
fn context() {
    TestServiceHandler::new()
        .context(|_, context| {
            assert_eq!(context.request_headers().get("TestHeader").unwrap(), "foo");
            Ok(())
        })
        .call()
        .uri("/test/context")
        .header("TestHeader", "foo")
        .send("context");
}

#[test]
fn small_request_body() {
    TestServiceHandler::new()
        .small_request_body(|body| {
            assert_eq!(body, "hello");
            Ok(())
        })
        .call()
        .uri("/test/smallRequestBody")
        .header("Content-Type", "application/json")
        .body(br#""hello""#)
        .send("smallRequestBody");

    TestServiceHandler::new()
        .small_request_body(|_| unreachable!())
        .call()
        .uri("/test/smallRequestBody")
        .header("Content-Type", "application/json")
        .body(br#""hello world""#)
        .error(ErrorCode::InvalidArgument)
        .send("smallRequestBody");
}

#[conjure_endpoints]
trait CustomService {
    #[endpoint(method = GET, path = "/test/queryParams")]
    fn query_params(
        &self,
        #[query(name = "normal")] normal: String,
        #[query(name = "list", decoder = FromStrSeqDecoder<_>)] list: Vec<i32>,
    ) -> Result<(), Error>;

    #[endpoint(method = GET, path = "/test/pathParams/{foo}/{baz}/raw")]
    fn path_params(&self, #[path] foo: String, #[path(name = "baz")] bar: i32)
        -> Result<(), Error>;

    #[endpoint(method = GET, path = "/base/{path:.*}")]
    fn wildcard_path_param(
        &self,
        #[path(name = "path", decoder = FromStrSeqDecoder<_>)] path: Vec<String>,
    ) -> Result<(), Error>;

    #[endpoint(method = GET, path = "/test/headers")]
    fn headers(
        &self,
        #[header(name = "Some-Custom-Header")] custom_header: String,
        #[header(name = "Some-Optional-Header", decoder = FromStrOptionDecoder)]
        optional_header: Option<i32>,
    ) -> Result<(), Error>;

    #[endpoint(method = POST, path = "/test/jsonRequest")]
    fn json_request(&self, #[body] body: String) -> Result<(), Error>;

    #[endpoint(method = GET, path = "/test/jsonResponse", produces = StdResponseSerializer)]
    fn json_response(&self) -> Result<String, Error>;

    #[endpoint(method = GET, path = "/test/authHeader")]
    fn auth_header(&self, #[auth] auth: BearerToken) -> Result<(), Error>;

    #[endpoint(method = GET, path = "/test/cookieHeader")]
    fn cookie_header(&self, #[auth(cookie_name = "foobar")] auth: BearerToken)
        -> Result<(), Error>;

    #[endpoint(method = POST, path = "/test/safeParams/{safe_path}/{unsafe_path}")]
    #[allow(clippy::too_many_arguments)]
    fn safe_params(
        &self,
        #[path(safe)] safe_path: String,
        #[path] unsafe_path: String,
        #[query(safe, name = "safeQuery")] safe_query: String,
        #[query(name = "unsafeQuery")] unsafe_query: String,
        #[header(safe, name = "Safe-Header")] safe_header: String,
        #[header(name = "Unsafe-Header")] unsafe_header: String,
        #[body(safe)] body: String,
    ) -> Result<(), Error>;

    #[endpoint(method = GET, path = "/test/context")]
    fn context(&self, #[context] context: RequestContext<'_>) -> Result<(), Error>;
}

// We can't annotate the trait with #[mockall] due to annoying interactions with #[conjure_endpoints]
mock! {
    CustomService {}

    impl CustomService for CustomService {
        fn query_params(&self, normal: String, list: Vec<i32>) -> Result<(), Error>;
        fn path_params(&self, foo: String, bar: i32) -> Result<(), Error>;
        fn wildcard_path_param(&self, path: Vec<String>) -> Result<(), Error>;
        fn headers(&self, custom_header: String, optional_header: Option<i32>) -> Result<(), Error>;
        fn json_request(&self, body: String) -> Result<(), Error>;
        fn json_response(&self) -> Result<String, Error>;
        fn auth_header(&self, auth: BearerToken) -> Result<(), Error>;
        fn cookie_header(&self, auth: BearerToken) -> Result<(), Error>;
        #[allow(clippy::too_many_arguments)]
        fn safe_params(
            &self,
            safe_path: String,
            unsafe_path: String,
            safe_query: String,
            unsafe_query: String,
            safe_header: String,
            unsafe_header: String,
            body: String,
        ) -> Result<(), Error>;
        fn context<'a>(&self, context: RequestContext<'a>) -> Result<(), Error>;
    }
}

#[test]
fn custom_query_params() {
    let mut mock = MockCustomService::new();
    mock.expect_query_params()
        .with(eq("hello world".to_string()), eq(vec![1, 2]))
        .returning(|_, _| Ok(()));
    Call::new(CustomServiceEndpoints::new(mock))
        .uri("/test/queryParams?normal=hello%20world&list=1&list=2")
        .send_sync("query_params");

    let mut mock = MockCustomService::new();
    mock.expect_query_params()
        .with(eq("foo".to_string()), eq(vec![]))
        .returning(|_, _| Ok(()));
    Call::new(CustomServiceEndpoints::new(mock))
        .uri("/test/queryParams?normal=foo")
        .send_sync("query_params");
}

#[test]
fn custom_path_params() {
    let mut mock = MockCustomService::new();
    mock.expect_path_params()
        .with(eq("hello world".to_string()), eq(42))
        .returning(|_, _| Ok(()));
    Call::new(CustomServiceEndpoints::new(mock))
        .path_param("foo", "hello%20world")
        .path_param("baz", "42")
        .send_sync("path_params");
}

#[test]
fn wildcard_path_param() {
    let mut mock = MockCustomService::new();
    mock.expect_wildcard_path_param()
        .with(eq(vec![
            "some".to_string(),
            "wildcard".to_string(),
            "match".to_string(),
        ]))
        .returning(|_| Ok(()));

    let custom_service = CustomServiceEndpoints::new(mock);
    let endpoint = get_endpoints(&custom_service, &Arc::new(ConjureRuntime::new()))
        .into_iter()
        .find(|endpoint| endpoint.name() == "wildcard_path_param")
        .expect("wildcard_path_param endpoint missing");
    let has_path_param_with_wildcard = endpoint.path().iter().any(|segment| {
        matches!(
            segment,
            PathSegment::Parameter { name, regex }
                if name == "path" && matches!(regex, Some(r) if r == ".*")
        )
    });
    assert!(has_path_param_with_wildcard);

    Call::new(custom_service)
        .path_param("path", "some/wildcard/match")
        .send_sync("wildcard_path_param");
}

#[test]
fn custom_headers() {
    let mut mock = MockCustomService::new();
    mock.expect_headers()
        .with(eq("hello world".to_string()), eq(Some(2)))
        .returning(|_, _| Ok(()));
    Call::new(CustomServiceEndpoints::new(mock))
        .header("Some-Custom-Header", "hello world")
        .header("Some-Optional-Header", "2")
        .send_sync("headers");

    let mut mock = MockCustomService::new();
    mock.expect_headers()
        .with(eq("hello world".to_string()), eq(None))
        .returning(|_, _| Ok(()));
    Call::new(CustomServiceEndpoints::new(mock))
        .header("Some-Custom-Header", "hello world")
        .send_sync("headers");
}

#[test]
fn custom_json_request() {
    let mut mock = MockCustomService::new();
    mock.expect_json_request()
        .with(eq("hello world".to_string()))
        .returning(|_| Ok(()));
    Call::new(CustomServiceEndpoints::new(mock))
        .header("Content-Type", "application/json")
        .body(br#""hello world""#)
        .send_sync("json_request");
}

#[test]
fn custom_json_response() {
    let mut mock = MockCustomService::new();
    mock.expect_json_response()
        .returning(|| Ok("hello world".to_string()));
    Call::new(CustomServiceEndpoints::new(mock))
        .header("Accept", "application/json")
        .response(TestBody::Json(r#""hello world""#.to_string()))
        .send_sync("json_response");
}

#[test]
fn custom_auth_header() {
    let mut mock = MockCustomService::new();
    mock.expect_auth_header()
        .with(eq(BearerToken::new("foobar").unwrap()))
        .returning(|_| Ok(()));
    Call::new(CustomServiceEndpoints::new(mock))
        .header("Authorization", "Bearer foobar")
        .send_sync("auth_header");
}

#[test]
fn custom_cookie_header() {
    let mut mock = MockCustomService::new();
    mock.expect_cookie_header()
        .with(eq(BearerToken::new("fizzbuzz").unwrap()))
        .returning(|_| Ok(()));
    Call::new(CustomServiceEndpoints::new(mock))
        .header("Cookie", "foobar=fizzbuzz")
        .send_sync("cookie_header");
}

#[test]
fn custom_safe_params() {
    let mut mock = MockCustomService::new();
    mock.expect_safe_params()
        .returning(|_, _, _, _, _, _, _| Ok(()));
    Call::new(CustomServiceEndpoints::new(mock))
        .uri("/test/safeParams?safeQuery=safe%20query%20value&unsafeQuery=unsafe%20query%20value")
        .path_param("safe_path", "safe path value")
        .path_param("unsafe_path", "unsafe path value")
        .header("Safe-Header", "safe header value")
        .header("Unsafe-Header", "unsafe header value")
        .header("Content-Type", "application/json")
        .body(br#""safe body value""#)
        .safe_param("safe_path", "safe path value")
        .safe_param("safe_query", "safe query value")
        .safe_param("safe_header", "safe header value")
        .safe_param("body", "safe body value")
        .send_sync("safe_params");
}

#[test]
fn custom_context() {
    let mut mock = MockCustomService::new();
    mock.expect_context()
        .withf(|ctx| ctx.request_headers().get("Test-Header").unwrap() == "hello world")
        .returning(|_| Ok(()));

    Call::new(CustomServiceEndpoints::new(mock))
        .header("Test-Header", "hello world")
        .send_sync("context");
}

#[conjure_endpoints]
trait CustomStreamingService<#[request_body] I, #[response_writer] O>
where
    O: Write,
{
    type StreamingResponseBody: WriteBody<O> + 'static + Send;

    #[endpoint(method = POST, path = "/test/stremaingRequest")]
    fn streaming_request(
        &self,
        #[body(deserializer = RawRequestDeserializer)] body: I,
    ) -> Result<(), Error>;

    #[endpoint(method = GET, path = "/test/streamingReponse", produces = RawResponseSerializer)]
    fn streaming_response(&self) -> Result<Self::StreamingResponseBody, Error>;
}

// We can't annotate the trait with #[mockall] due to annoying interactions with #[conjure_endpoints]
mock! {
    CustomStreamingService<I, O> {}

    impl<I, O> CustomStreamingService<I, O> for CustomStreamingService<I, O>
    where
        O: Write
    {
        type StreamingResponseBody = TestBodyWriter;

        fn streaming_request(&self, body: I) -> Result<(), Error>;
        fn streaming_response(&self) -> Result<TestBodyWriter, Error>;
    }
}

struct RawRequestDeserializer;

impl<I> DeserializeRequest<I, I> for RawRequestDeserializer {
    fn deserialize(_: &ConjureRuntime, _: &HeaderMap, body: I) -> Result<I, Error> {
        Ok(body)
    }
}

struct RawResponseSerializer;

impl<T, O> SerializeResponse<T, O> for RawResponseSerializer
where
    T: WriteBody<O> + 'static + Send,
{
    fn serialize(
        _: &ConjureRuntime,
        _: &HeaderMap,
        value: T,
    ) -> Result<Response<ResponseBody<O>>, Error> {
        Ok(Response::new(ResponseBody::Streaming(Box::new(value))))
    }
}

struct TestBodyWriter;

impl<O> WriteBody<O> for TestBodyWriter
where
    O: Write,
{
    fn write_body(self: Box<Self>, w: &mut O) -> Result<(), Error> {
        w.write_all(b"hello world").map_err(Error::internal_safe)
    }
}

#[test]
fn custom_streaming_request() {
    let mut mock = MockCustomStreamingService::new();
    mock.expect_streaming_request()
        .with(eq(RemoteBody(b"hello world".to_vec())))
        .returning(|_| Ok(()));

    Call::new(CustomStreamingServiceEndpoints::new(mock))
        .body(b"hello world")
        .send_sync("streaming_request");
}

#[test]
fn custom_streaming_response() {
    let mut mock = MockCustomStreamingService::new();
    mock.expect_streaming_response()
        .returning(|| Ok(TestBodyWriter));

    Call::new(CustomStreamingServiceEndpoints::new(mock))
        .response(TestBody::Streaming(b"hello world".to_vec()))
        .send_sync("streaming_response");
}

#[conjure_endpoints(name = "service_name")]
trait CustomConfig {
    #[endpoint(method = GET, path = "/path", name = "name")]
    fn foo(&self) -> Result<(), Error>;
}

// We can't annotate the trait with #[mockall] due to annoying interactions with #[conjure_endpoints]
mock! {
    CustomConfig {}

    impl CustomConfig for CustomConfig {
        fn foo(&self) -> Result<(), Error>;
    }
}

#[test]
fn custom_config() {
    let endpoints: Vec<Box<dyn Endpoint<RemoteBody, Vec<u8>> + Sync + Send>> =
        CustomConfigEndpoints::new(MockCustomConfig::new())
            .endpoints(&Arc::new(ConjureRuntime::new()));

    assert_eq!(endpoints[0].service_name(), "service_name");
    assert_eq!(endpoints[0].name(), "name");
}
