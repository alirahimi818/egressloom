use egressloom::{
    offline::{Engine, DEFAULT_POLICY},
    runtime::{Scope, Sessions},
    Denial,
};
use serde_json::json;
use std::{thread, time::Duration};

const OWNER: Scope = Scope {
    tenant: 1,
    principal: 2,
    destination: 3,
};
const INPUT: &str = r#"{"input":"qa@example.invalid"}"#;

fn service(capacity: usize, ttl: Duration) -> Sessions {
    Sessions::new(Engine::new(DEFAULT_POLICY).unwrap(), capacity, ttl).unwrap()
}

#[test]
fn one_hundred_live_sessions_share_one_engine_but_not_mappings() {
    let service = &service(100, Duration::from_secs(60));
    let live: Vec<_> = thread::scope(|threads| {
        let jobs: Vec<_> = (0..100)
            .map(|i| {
                threads.spawn(move || {
                    let scope = Scope {
                        tenant: i % 2,
                        principal: i / 2,
                        ..OWNER
                    };
                    let original = format!("case{i}@example.invalid");
                    let input = json!({"input":original}).to_string();
                    let (handle, document) = service.begin(scope, &input).unwrap();
                    let token = document.into_value()["input"].as_str().unwrap().to_owned();
                    assert!(token.starts_with("[EL_"));
                    (scope, handle, token, original)
                })
            })
            .collect();
        jobs.into_iter().map(|job| job.join().unwrap()).collect()
    });
    assert_eq!(service.begin(OWNER, INPUT).err(), Some(Denial::Limit));
    for (scope, handle, token, _) in &live {
        for other in [
            Scope {
                tenant: scope.tenant ^ 1,
                ..*scope
            },
            Scope {
                principal: scope.principal + 1,
                ..*scope
            },
            Scope {
                destination: 4,
                ..*scope
            },
        ] {
            assert_eq!(
                service.finish_display(other, *handle, token.as_bytes()),
                Err(Denial::Policy)
            );
            assert_eq!(service.cancel(other, *handle), Err(Denial::Policy));
        }
    }
    let reply = live
        .iter()
        .map(|row| row.2.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    thread::scope(|threads| {
        for (scope, handle, token, original) in &live {
            let reply = &reply;
            threads.spawn(move || {
                let restored = service
                    .finish_display(*scope, *handle, reply.as_bytes())
                    .unwrap();
                assert_eq!(restored, reply.replace(token, original));
                assert_eq!(
                    service.finish_display(*scope, *handle, reply.as_bytes()),
                    Err(Denial::Policy)
                );
            });
        }
    });
}

#[test]
fn expiration_cancellation_and_invalid_utf8_discard_claims() {
    let short = service(1, Duration::from_millis(1));
    let (expired, _) = short.begin(OWNER, INPUT).unwrap();
    thread::sleep(Duration::from_millis(10));
    short.sweep().unwrap();
    assert_eq!(short.cancel(OWNER, expired), Err(Denial::Policy));
    assert!(short.begin(OWNER, INPUT).is_ok());

    let service = service(1, Duration::from_secs(30));
    let (cancelled, _) = service.begin(OWNER, INPUT).unwrap();
    service.cancel(OWNER, cancelled).unwrap();
    assert_eq!(
        service.finish_display(OWNER, cancelled, b"reply"),
        Err(Denial::Policy)
    );
    let (broken, _) = service.begin(OWNER, INPUT).unwrap();
    assert_eq!(
        service.finish_display(OWNER, broken, b"partial\xf0"),
        Err(Denial::Unsupported)
    );
    assert_eq!(service.cancel(OWNER, broken), Err(Denial::Policy));
    assert!(service.begin(OWNER, INPUT).is_ok());
}

#[test]
fn completion_and_cancellation_have_one_winner() {
    let service = service(1, Duration::from_secs(30));
    for _ in 0..30 {
        let (handle, _) = service.begin(OWNER, INPUT).unwrap();
        thread::scope(|threads| {
            let cancel = threads.spawn(|| service.cancel(OWNER, handle));
            let complete = threads.spawn(|| service.finish_display(OWNER, handle, b"reply"));
            assert_ne!(
                cancel.join().unwrap().is_ok(),
                complete.join().unwrap().is_ok()
            );
        });
    }
}
