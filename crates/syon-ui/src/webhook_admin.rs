//! Altas, bajas e interruptor de los destinos de webhooks que pide la interfaz. Es lógica pura sobre el puerto
//! [`WebhookEndpointStore`], sin GPUI, para probarla con un almacén en memoria: la regla de qué es un destino válido es
//! la de `syon-app` (`validate_endpoints`), la misma que aplica `syon webhooks`.

use crate::i18n::t;
use std::{collections::BTreeSet, fmt};
use syon_app::{
    WebhookEndpoint, WebhookEndpointError, WebhookEndpointStore, WebhookEventType, WebhookFormat,
    WebhookListError, WebhookPlatform, WebhookSecret, WebhookStoreError, WebhookUrl,
    validate_endpoints,
};

/// Lo que la persona rellenó en el formulario de un destino nuevo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewWebhook {
    /// Nombre que se muestra.
    pub name: String,
    /// Dirección a la que se hace el `POST`.
    pub url: String,
    /// Formato de la carga.
    pub format: WebhookFormat,
    /// Eventos que recibe.
    pub events: BTreeSet<WebhookEventType>,
    /// Orígenes de los que recibe eventos.
    pub platforms: BTreeSet<WebhookPlatform>,
    /// Secreto de firma. Vacío, o con formato Discord, no se firma.
    pub secret: String,
}

/// Por qué no se pudo hacer un cambio. Nunca cita la dirección ni el secreto.
#[derive(Debug)]
pub enum WebhookAdminError {
    /// No hay ningún destino con ese identificador.
    NotFound,
    /// El destino nuevo no es válido por sí mismo.
    Endpoint(WebhookEndpointError),
    /// La lista que quedaría no es válida (nombre repetido, por ejemplo).
    List(WebhookListError),
    /// No se pudo leer o escribir `webhooks.toml`.
    Store(WebhookStoreError),
}

impl fmt::Display for WebhookAdminError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => f.write_str(&t!("webhooks-error-not-found")),
            Self::Endpoint(error) => fmt::Display::fmt(error, f),
            Self::List(error) => fmt::Display::fmt(error, f),
            Self::Store(error) => fmt::Display::fmt(error, f),
        }
    }
}

impl From<WebhookStoreError> for WebhookAdminError {
    fn from(error: WebhookStoreError) -> Self {
        Self::Store(error)
    }
}

/// Arma el destino a partir del formulario. El secreto solo cuenta con formato genérico y no se recorta salvo para
/// saber si está vacío.
pub fn build_endpoint(
    new: NewWebhook,
    id: String,
) -> Result<WebhookEndpoint, WebhookEndpointError> {
    let url = WebhookUrl::parse(&new.url)?;
    let secret = if new.format == WebhookFormat::Generic && !new.secret.trim().is_empty() {
        Some(WebhookSecret::new(new.secret.trim())?)
    } else {
        None
    };
    let endpoint = WebhookEndpoint {
        id,
        name: new.name.trim().to_owned(),
        url,
        format: new.format,
        events: new.events,
        platforms: new.platforms,
        secret,
        enabled: true,
    };
    endpoint.validate()?;
    Ok(endpoint)
}

/// Añade un destino nuevo (activo) al final de la lista guardada.
pub fn add(
    store: &dyn WebhookEndpointStore,
    new: NewWebhook,
    id: String,
) -> Result<(), WebhookAdminError> {
    let endpoint = build_endpoint(new, id).map_err(WebhookAdminError::Endpoint)?;
    let mut endpoints = store.load()?;
    endpoints.push(endpoint);
    validate_endpoints(&endpoints).map_err(WebhookAdminError::List)?;
    store.save(&endpoints)?;
    Ok(())
}

/// Qué hacer con el secreto de un destino que se edita.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecretChange {
    /// Dejar el que tiene (o la falta de él).
    Keep,
    /// Dejar de firmar.
    Remove,
    /// Firmar con este secreto, en lugar del anterior.
    Set(String),
}

/// Lo que la persona cambió en el formulario de un destino que ya existe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditWebhook {
    /// Nombre que se muestra.
    pub name: String,
    /// Dirección nueva. `None` (o vacía) deja la que tiene, que la interfaz nunca vuelve a mostrar.
    pub url: Option<String>,
    /// Formato de la carga.
    pub format: WebhookFormat,
    /// Eventos que recibe.
    pub events: BTreeSet<WebhookEventType>,
    /// Orígenes de los que recibe eventos.
    pub platforms: BTreeSet<WebhookPlatform>,
    /// Qué hacer con el secreto.
    pub secret: SecretChange,
}

/// El destino `current` con los cambios de `edit`: conserva el identificador, si está activo, y la dirección y el secreto
/// que no se tocaron. Con formato Discord no queda firma.
pub fn build_edited(
    current: &WebhookEndpoint,
    edit: EditWebhook,
) -> Result<WebhookEndpoint, WebhookEndpointError> {
    let url = match edit.url.as_deref().map(str::trim) {
        Some(url) if !url.is_empty() => WebhookUrl::parse(url)?,
        _ => current.url.clone(),
    };
    let secret = if edit.format == WebhookFormat::Discord {
        None
    } else {
        match edit.secret {
            SecretChange::Keep => current.secret.clone(),
            SecretChange::Remove => None,
            SecretChange::Set(secret) if secret.trim().is_empty() => current.secret.clone(),
            SecretChange::Set(secret) => Some(WebhookSecret::new(secret.trim())?),
        }
    };
    let endpoint = WebhookEndpoint {
        id: current.id.clone(),
        name: edit.name.trim().to_owned(),
        url,
        format: edit.format,
        events: edit.events,
        platforms: edit.platforms,
        secret,
        enabled: current.enabled,
    };
    endpoint.validate()?;
    Ok(endpoint)
}

/// Comprueba de `edit` lo que se puede saber sin leer el archivo (nombre, eventos, orígenes, dirección y secreto nuevos),
/// para avisar en el formulario sin cerrarlo. No mira nombres repetidos ni la dirección guardada.
pub fn precheck_edit(edit: &EditWebhook) -> Result<(), WebhookEndpointError> {
    let stand_in = build_endpoint(
        NewWebhook {
            name: "destino".to_owned(),
            url: "https://example.com/".to_owned(),
            format: WebhookFormat::Generic,
            events: BTreeSet::from([WebhookEventType::Reward]),
            platforms: BTreeSet::from([WebhookPlatform::Kick]),
            secret: String::new(),
        },
        "destino".to_owned(),
    )?;
    build_edited(&stand_in, edit.clone()).map(drop)
}

/// Guarda los cambios del destino `id`. Falla si ya no existe o si el resultado no es válido.
pub fn edit(
    store: &dyn WebhookEndpointStore,
    id: &str,
    edit: EditWebhook,
) -> Result<(), WebhookAdminError> {
    let mut endpoints = store.load()?;
    let index = endpoints
        .iter()
        .position(|endpoint| endpoint.id == id)
        .ok_or(WebhookAdminError::NotFound)?;
    endpoints[index] =
        build_edited(&endpoints[index], edit).map_err(WebhookAdminError::Endpoint)?;
    validate_endpoints(&endpoints).map_err(WebhookAdminError::List)?;
    store.save(&endpoints)?;
    Ok(())
}

/// Activa o desactiva el destino `id`.
pub fn set_enabled(
    store: &dyn WebhookEndpointStore,
    id: &str,
    enabled: bool,
) -> Result<(), WebhookAdminError> {
    let mut endpoints = store.load()?;
    let endpoint = endpoints
        .iter_mut()
        .find(|endpoint| endpoint.id == id)
        .ok_or(WebhookAdminError::NotFound)?;
    if endpoint.enabled != enabled {
        endpoint.enabled = enabled;
        store.save(&endpoints)?;
    }
    Ok(())
}

/// Quita el destino `id`.
pub fn remove(store: &dyn WebhookEndpointStore, id: &str) -> Result<(), WebhookAdminError> {
    let mut endpoints = store.load()?;
    let index = endpoints
        .iter()
        .position(|endpoint| endpoint.id == id)
        .ok_or(WebhookAdminError::NotFound)?;
    endpoints.remove(index);
    store.save(&endpoints)?;
    Ok(())
}

/// El destino `id`, completo, para enviarle una prueba.
pub fn find(
    store: &dyn WebhookEndpointStore,
    id: &str,
) -> Result<WebhookEndpoint, WebhookAdminError> {
    store
        .load()?
        .into_iter()
        .find(|endpoint| endpoint.id == id)
        .ok_or(WebhookAdminError::NotFound)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct MemoryStore(Mutex<Vec<WebhookEndpoint>>);

    impl WebhookEndpointStore for MemoryStore {
        fn load(&self) -> Result<Vec<WebhookEndpoint>, WebhookStoreError> {
            Ok(self.0.lock().unwrap().clone())
        }

        fn save(&self, endpoints: &[WebhookEndpoint]) -> Result<(), WebhookStoreError> {
            *self.0.lock().unwrap() = endpoints.to_vec();
            Ok(())
        }
    }

    fn form(name: &str) -> NewWebhook {
        NewWebhook {
            name: name.to_owned(),
            url: "https://example.com/hook".to_owned(),
            format: WebhookFormat::Generic,
            events: BTreeSet::from([WebhookEventType::Reward]),
            platforms: BTreeSet::from([WebhookPlatform::Kick]),
            secret: "  s3cret ".to_owned(),
        }
    }

    #[test]
    fn un_alta_valida_queda_activa_y_firmada() {
        let store = MemoryStore::default();
        add(&store, form(" Casa "), "a1".to_owned()).unwrap();
        let saved = store.load().unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].name, "Casa");
        assert!(saved[0].enabled);
        assert_eq!(saved[0].secret.as_ref().unwrap().expose(), "s3cret");
    }

    #[test]
    fn discord_no_se_firma_aunque_haya_secreto() {
        let mut new = form("Discord");
        new.format = WebhookFormat::Discord;
        new.url = "https://discord.com/api/webhooks/1/t".to_owned();
        let endpoint = build_endpoint(new, "d1".to_owned()).unwrap();
        assert!(endpoint.secret.is_none());
    }

    #[test]
    fn un_secreto_vacio_deja_el_destino_sin_firma() {
        let mut new = form("Casa");
        new.secret = "   ".to_owned();
        let endpoint = build_endpoint(new, "a1".to_owned()).unwrap();
        assert!(endpoint.secret.is_none());
    }

    #[test]
    fn un_alta_invalida_no_guarda_nada() {
        let store = MemoryStore::default();
        let mut bad_url = form("Casa");
        bad_url.url = "no es una dirección".to_owned();
        assert!(matches!(
            add(&store, bad_url, "a1".to_owned()),
            Err(WebhookAdminError::Endpoint(
                WebhookEndpointError::InvalidUrl(_)
            ))
        ));
        let mut no_events = form("Casa");
        no_events.events.clear();
        assert!(matches!(
            add(&store, no_events, "a2".to_owned()),
            Err(WebhookAdminError::Endpoint(WebhookEndpointError::NoEvents))
        ));
        assert!(store.load().unwrap().is_empty());
    }

    #[test]
    fn un_nombre_repetido_se_rechaza_sin_distinguir_mayusculas() {
        let store = MemoryStore::default();
        add(&store, form("Casa"), "a1".to_owned()).unwrap();
        let error = add(&store, form("CASA"), "a2".to_owned()).unwrap_err();
        assert!(matches!(
            error,
            WebhookAdminError::List(WebhookListError {
                error: WebhookEndpointError::DuplicateName,
                ..
            })
        ));
        assert_eq!(store.load().unwrap().len(), 1);
    }

    #[test]
    fn el_interruptor_y_la_baja_buscan_por_identificador() {
        let store = MemoryStore::default();
        add(&store, form("Casa"), "a1".to_owned()).unwrap();
        set_enabled(&store, "a1", false).unwrap();
        assert!(!store.load().unwrap()[0].enabled);
        assert!(matches!(
            set_enabled(&store, "nada", true),
            Err(WebhookAdminError::NotFound)
        ));
        assert!(find(&store, "a1").is_ok());
        remove(&store, "a1").unwrap();
        assert!(store.load().unwrap().is_empty());
        assert!(matches!(
            remove(&store, "a1"),
            Err(WebhookAdminError::NotFound)
        ));
    }

    fn edit_of(name: &str) -> EditWebhook {
        EditWebhook {
            name: name.to_owned(),
            url: None,
            format: WebhookFormat::Generic,
            events: BTreeSet::from([WebhookEventType::Reward]),
            platforms: BTreeSet::from([WebhookPlatform::Kick]),
            secret: SecretChange::Keep,
        }
    }

    #[test]
    fn editar_sin_tocar_la_direccion_ni_el_secreto_los_conserva() {
        let store = MemoryStore::default();
        add(&store, form("Casa"), "a1".to_owned()).unwrap();
        set_enabled(&store, "a1", false).unwrap();
        let before = store.load().unwrap().remove(0);

        let mut change = edit_of("Casa nueva");
        change.events = BTreeSet::from([WebhookEventType::Follow, WebhookEventType::Chat]);
        edit(&store, "a1", change).unwrap();

        let after = store.load().unwrap().remove(0);
        assert_eq!(after.name, "Casa nueva");
        assert_eq!(after.id, "a1");
        assert!(!after.enabled);
        assert_eq!(after.url, before.url);
        assert_eq!(after.secret, before.secret);
        assert_eq!(after.events.len(), 2);
    }

    #[test]
    fn editar_puede_cambiar_la_direccion_y_el_secreto_o_quitar_la_firma() {
        let store = MemoryStore::default();
        add(&store, form("Casa"), "a1".to_owned()).unwrap();

        let mut change = edit_of("Casa");
        change.url = Some("https://example.org/otro".to_owned());
        change.secret = SecretChange::Set(" nuevo ".to_owned());
        edit(&store, "a1", change).unwrap();
        let saved = store.load().unwrap().remove(0);
        assert_eq!(saved.url.host(), "example.org");
        assert_eq!(saved.secret.as_ref().unwrap().expose(), "nuevo");

        let mut change = edit_of("Casa");
        change.secret = SecretChange::Remove;
        edit(&store, "a1", change).unwrap();
        assert!(store.load().unwrap()[0].secret.is_none());
    }

    #[test]
    fn un_secreto_nuevo_vacio_conserva_el_actual_y_discord_no_firma() {
        let store = MemoryStore::default();
        add(&store, form("Casa"), "a1".to_owned()).unwrap();

        let mut change = edit_of("Casa");
        change.secret = SecretChange::Set("  ".to_owned());
        edit(&store, "a1", change).unwrap();
        assert!(store.load().unwrap()[0].secret.is_some());

        let mut change = edit_of("Casa");
        change.format = WebhookFormat::Discord;
        change.url = Some("https://discord.com/api/webhooks/1/t".to_owned());
        edit(&store, "a1", change).unwrap();
        let saved = store.load().unwrap().remove(0);
        assert_eq!(saved.format, WebhookFormat::Discord);
        assert!(saved.secret.is_none());
    }

    #[test]
    fn una_edicion_invalida_no_guarda_nada() {
        let store = MemoryStore::default();
        add(&store, form("Casa"), "a1".to_owned()).unwrap();
        add(&store, form("Otra"), "a2".to_owned()).unwrap();
        let before = store.load().unwrap();

        let mut no_events = edit_of("Casa");
        no_events.events.clear();
        assert!(matches!(
            edit(&store, "a1", no_events),
            Err(WebhookAdminError::Endpoint(WebhookEndpointError::NoEvents))
        ));
        let mut bad_url = edit_of("Casa");
        bad_url.url = Some("no es una dirección".to_owned());
        assert!(edit(&store, "a1", bad_url).is_err());
        assert!(matches!(
            edit(&store, "a1", edit_of("OTRA")),
            Err(WebhookAdminError::List(_))
        ));
        assert!(matches!(
            edit(&store, "nada", edit_of("Casa")),
            Err(WebhookAdminError::NotFound)
        ));
        assert_eq!(store.load().unwrap(), before);
    }

    #[test]
    fn la_comprobacion_previa_avisa_de_lo_que_se_sabe_sin_leer_el_archivo() {
        assert!(precheck_edit(&edit_of("Casa")).is_ok());
        let mut no_name = edit_of("  ");
        no_name.url = None;
        assert!(matches!(
            precheck_edit(&no_name),
            Err(WebhookEndpointError::EmptyName)
        ));
        let mut no_platforms = edit_of("Casa");
        no_platforms.platforms.clear();
        assert!(matches!(
            precheck_edit(&no_platforms),
            Err(WebhookEndpointError::NoPlatforms)
        ));
    }
}
