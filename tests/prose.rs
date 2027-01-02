use egressloom::{
    offline::{Engine, DEFAULT_POLICY},
    Denial,
};
use serde_json::json;

#[test]
fn prose_preserves_surrounding_text() {
    let engine = Engine::new(DEFAULT_POLICY).unwrap();
    let token = regex::Regex::new(r"\[EL_[0-9a-f]{32}\]").unwrap();
    for (cue, value, tail) in [
        (
            "Moved near ",
            "26B Cedar Road, Apt 5, West Hill, CA 92222",
            " yesterday.",
        ),
        ("", "14 Elm Rd., London SW1A 1AA", "."),
        (
            "Vertrag: ",
            "Am alten Markt 9, 12345 Neustadt",
            " am Freitag.",
        ),
        ("Nearby: ", "9 Test Lane, St. Paul, MN 55101", " at noon."),
        ("Depot: ", "7 Test Blvd, Ft. Worth, TX 76102", "."),
        ("Abholung in ", "Seestraße 11, Potsdam", " morgen."),
        ("Invoice for ", "18 Spring St., Apt 3B", "."),
        ("", "15 Maple Road, Leeds", ": back entrance."),
        ("Ort ", "Testweg 4, 12345 Neustadt", ": bitte klingeln."),
        ("String 1, ", "Testweg 3, 12345 Bad Neustadt", "."),
        ("Lieferung An ", "Testweg 6, 12345 Neustadt", "."),
        ("", "Anne-Marie O’Test", " replied yesterday."),
        ("Dr. ", "Émile von West", " confirmed the booking."),
        ("The new hire, ", "Elisa Nord", ", starts today."),
        ("Hallo, ich bin ", "Jana Berg", " aus dem Einkauf."),
        ("", "Peter L. Beispiel", " ruft am Freitag an."),
        ("Frau ", "Anna Test", " hat angerufen."),
        ("My manager, please contact ", "Lena Beispiel", "."),
        ("This is ", "Jane Winter", " from billing."),
        ("", "Emma Klein", " hat gerade angerufen."),
        ("", "Alex Hill", " sent a note."),
        ("Could ", "Ana van Berg", " review this?"),
        ("For billing, we spoke with Dr. ", "Noah Example", "."),
        ("Für den Versand ist ", "Eva Nord", " zuständig."),
        ("Kind regards,\r\n  ", "Lisa Example", "\r\nEngineering"),
        ("Viele Grüße, ", "Nora Test", "."),
        ("Signed off by ", "Robin Example", " last week."),
        ("My name is ", "Quality Assurance", "."),
        ("Geprüft von Frau ", "Interne Revision", "."),
        (
            "Forward the letter to ",
            "13 Test Lane, Sample Bay",
            " today.",
        ),
        (
            "Der Brief soll an ",
            "Am grünen Markt 8, 12345 Neustadt",
            " gehen.",
        ),
        ("Wir treffen uns in der ", "Neuen Straße 4", " um neun."),
        ("Our office is at ", "72 Spring Road", "."),
        ("Reviewed by ", "Élodie von Nord", " yesterday."),
        ("Geprüft von ", "Jörg Müller-Test", "; Status: offen"),
        ("Our colleague is ", "Ana O’Demo", "."),
        (
            "Treffpunkt ist ",
            "Beispielstraße 14a, 12345 Neustadt",
            " um 9 Uhr.",
        ),
        ("Bitte liefern an ", "Neue Straße 8-10", "."),
        (
            "The parcel goes to ",
            "8 West Sample Drive, Test Harbor",
            " before noon.",
        ),
        ("Deliver to ", "18 Demo Road, Test Bay, CA 92222-0123", "."),
        (
            "Ship to ",
            "27 Meadow Rd., Apt 12B, East Bay, CA 90001",
            " by noon.",
        ),
        ("Deliver to ", "8 Copper St, Suite 5", "."),
        (
            "Lieferung an ",
            "Testweg 4, Wohnung 7, 12345 Neustadt",
            " am Mittwoch.",
        ),
        ("Ship to ", "13 Green Rd., East Bay, CA 90001", "."),
        ("I live at ", "22 Spring St", ". Call first."),
        (
            "Lieferung an ",
            "Teststr. 14, 60311 Frankfurt am Main",
            " bis morgen.",
        ),
        (
            "Das Paket geht an ",
            "Neue Str. 4, 12345 Neustadt an der Aue",
            " am Montag.",
        ),
        (
            "Bitte liefern an ",
            "Uferweg 5, 12345 Bad Test",
            " am Freitag.",
        ),
        ("Meet at ", "6 Example Court, London SW1A 1AA", " at 4."),
        (
            "Ship to ",
            "7 Test Lane\r\nSuite 9\r\nSample Bay, NY 10001",
            "\r\nPriority: low",
        ),
    ] {
        let input = format!("Case #84001:\n{cue}{value}{tail}");
        let (doc, vault) = engine.process(&json!({"input":input}).to_string()).unwrap();
        let body = doc.into_value();
        let out = body["input"].as_str().unwrap();
        assert_eq!(
            token.replace_all(out, "#"),
            format!("Case #84001:\n{cue}#{tail}")
        );
        let mut display = vault.display();
        assert_eq!(
            display.push(out.as_bytes()).unwrap() + &display.finish().unwrap(),
            input
        );
    }
    for text in [
        "Case #84001: Reviewed by Technical Support.",
        "Release Notes arrived yesterday.",
        "Project Blue arrived on time.",
        "The client, Demo Corp, is moving.",
        "This is Example Software.",
        "Unsere Plattform meldet sich automatisch.",
        "The System replied with an error.",
        "Technical Support called back.",
        "Interne Revision antwortete gestern.",
        "Ich bin im Büro.",
        "I'm Not Sure.",
        "The new product, North Star, launches tomorrow.",
        "Approved by the team.",
        "Signed off by Quality Assurance.",
        "Geprüft von Interne Revision.",
        "Could Customer Support help us?",
        "Can North Station open earlier?",
        "Viele Grüße aus Köln!",
        "Best regards,\n\nNot A Signature",
        "Wir treffen uns am Bahnhof um acht.",
        "Please forward the package to 8 teams.",
        "Meet at 8 tomorrow.",
        "Ship to 42 pending orders",
        "Ship to 5 River Roadmap teams.",
        "Meet at 9 North Station.",
        "Lieferung an Paketstation 77",
        "Build 42: West Sample Drive",
        "Ticket #33 North Road, Status: pending",
        "Spring 5, Release Candidate",
        "Java String 1, Boolean 2",
        "Near 27 River Avenue without a city",
        "Auf dem Server 2, Status: aktiv",
        "Treffpunkt ist um 8 Uhr.",
    ] {
        let (doc, _) = engine.process(&json!({"input":text}).to_string()).unwrap();
        assert_eq!(doc.into_value()["input"], text);
    }
}

#[test]
fn split_prose_enforces_policy_before_any_release() {
    let wire = json!({"messages":[{"role":"user","content":[
        {"type":"text","text":"Freigege"},
        {"type":"text","text":"ben von Ana Demo.\n7 Example Ro"},
        {"type":"text","text":"ad, Test Bay."}
    ]}]})
    .to_string();
    for (policy, denial) in [
        (r#"{"base-person-label":"ask"}"#, Denial::ApprovalRequired),
        (
            r#"{"base-person-label":"ask","base-address-label":"deny"}"#,
            Denial::Policy,
        ),
    ] {
        assert_eq!(
            Engine::new(policy).unwrap().process(&wire).err(),
            Some(denial)
        );
    }
}

#[test]
fn subject_names_block_release_across_split_content() {
    let wire = json!({"messages":[{"role":"user","content":[
        {"type":"text","text":"Ana von "},
        {"type":"text","text":"Nord rep"},
        {"type":"text","text":"lied yesterday."}
    ]}]})
    .to_string();
    for (mode, reason) in [("ask", Denial::ApprovalRequired), ("deny", Denial::Policy)] {
        let policy = json!({"base-person-label":mode}).to_string();
        assert_eq!(
            Engine::new(&policy).unwrap().process(&wire).err(),
            Some(reason)
        );
    }
}
