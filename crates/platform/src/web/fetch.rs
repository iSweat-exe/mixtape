use js_sys::{Array, Uint8Array};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Headers, RequestInit};

use crate::http::{Http, Request, Response};
use crate::{Error, Result};

/// HTTP du navigateur, avec `fetch`.
///
/// Limites propres au navigateur : le serveur doit autoriser l'origine (CORS), les
/// en-têtes réservés (`User-Agent`, `Cookie`…) sont ignorés, et le délai de la requête
/// n'est pas appliqué.
#[derive(Debug, Default, Clone, Copy)]
pub struct FetchHttp;

fn net(e: JsValue) -> Error {
    Error::Network(e.as_string().unwrap_or_else(|| format!("{e:?}")))
}

#[async_trait::async_trait(?Send)]
impl Http for FetchHttp {
    async fn send(
        &self,
        request: Request,
    ) -> Result<Response> {
        let init = RequestInit::new();
        init.set_method(request.method.as_str());
        let headers = Headers::new().map_err(net)?;
        for (k, v) in &request.headers {
            headers.append(k, v).map_err(net)?;
        }
        init.set_headers(&headers);
        if let Some(body) = &request.body {
            init.set_body(&Uint8Array::from(body.as_slice()));
        }

        let window = web_sys::window().ok_or_else(|| Error::Unavailable("window".into()))?;
        let response: web_sys::Response =
            JsFuture::from(window.fetch_with_str_and_init(&request.full_url(), &init))
                .await
                .map_err(net)?
                .dyn_into()
                .map_err(|_| Error::Network("réponse inattendue".into()))?;

        let mut out_headers = Vec::new();
        if let Some(iter) = js_sys::try_iter(&response.headers().entries()).map_err(net)? {
            for item in iter {
                let pair: Array = item.map_err(net)?.into();
                if let (Some(k), Some(v)) = (pair.get(0).as_string(), pair.get(1).as_string()) {
                    out_headers.push((k, v));
                }
            }
        }
        let buffer = JsFuture::from(response.array_buffer().map_err(net)?).await.map_err(net)?;
        Ok(Response {
            status: response.status(),
            headers: out_headers,
            body: Uint8Array::new(&buffer).to_vec(),
        })
    }
}
