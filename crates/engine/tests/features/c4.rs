//! C4: the context, container and component diagrams drawn from arch items.

use carvestone_engine::arch_c4::{c4_component, c4_container, c4_context};

use crate::support::Store;

fn item(store: &Store, id: &str, front: &str, body: &str) {
    store.write(&format!("stone/{id}.md"), &format!("---\n{front}\n---\n\n{body}"));
}

/// A product of two child systems, a person, an outside system and a store. The buyer reaches the
/// site, the site calls the api and the payments, the api writes the store and the payments, and the
/// api's orders component writes the store too. `routes` calls `orders` in code only.
fn shop() -> Store {
    let store = Store::new();
    store.write("stone/config.yml", "project: t\ntask_prefix: CS\ncode_roots: [src/]\n");
    item(
        &store,
        "arch/shop",
        "type: system\ntitle: Shop\ndescription: Sells things online.",
        "",
    );
    item(
        &store,
        "arch/shop/web",
        "type: system\ntitle: Web shop\nparent: arch/shop\ndescription: Takes the orders.",
        "",
    );
    item(
        &store,
        "arch/shop/back",
        "type: system\ntitle: Back office\nparent: arch/shop",
        "",
    );
    item(
        &store,
        "arch/shop/web/site",
        "type: container\ntitle: Site\nparent: arch/shop/web\ntechnology: React\ndescription: Shows the shop.\nuses: [arch/shop/back/api, arch/pay]",
        "## Uses\n\n- [[arch/shop/back/api]]: Places orders (HTTP)\n- [[arch/pay]]: Sends card details (HTTP)\n",
    );
    item(
        &store,
        "arch/shop/back/api",
        "type: container\ntitle: Api\nparent: arch/shop/back\ntechnology: Rust\ndescription: Serves orders.\nuses: [arch/shop/back/db, arch/pay]\ncode: [src/lib.rs]",
        "## Uses\n\n- [[arch/shop/back/db]]: Saves orders (SQL)\n- [[arch/pay]]: Charges cards (HTTPS)\n",
    );
    item(
        &store,
        "arch/shop/back/db",
        "type: container\ntitle: Orders DB\nparent: arch/shop/back\nkind: store\ntechnology: PostgreSQL\ndescription: Keeps every order.",
        "",
    );
    item(
        &store,
        "arch/shop/back/api/orders",
        "type: component\ntitle: Orders\nparent: arch/shop/back/api\nuses: [arch/shop/back/db]\ncode: [src/orders.rs]",
        "## Uses\n\n- [[arch/shop/back/db]]: Writes rows (SQL)\n",
    );
    item(
        &store,
        "arch/shop/back/api/routes",
        "type: component\ntitle: Routes\nparent: arch/shop/back/api\ndescription: Maps URLs.\ncode: [src/routes.rs]",
        "",
    );
    item(
        &store,
        "arch/buyer",
        "type: system\ntitle: Buyer\nkind: person\ndescription: Buys things.\nuses: [arch/shop/web/site]",
        "## Uses\n\n- [[arch/shop/web/site]]: Browses items (HTTPS)\n",
    );
    item(
        &store,
        "arch/pay",
        "type: system\ntitle: Payments\nkind: external\ndescription: Takes the money.",
        "",
    );
    store.write("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n");
    store.write("src/lib.rs", "pub mod orders;\npub mod routes;\n");
    store.write("src/orders.rs", "pub fn place() -> u32 {\n    1\n}\n");
    store.write(
        "src/routes.rs",
        "use crate::orders::place;\n\npub fn post() -> u32 {\n    place()\n}\n",
    );
    store.git_track();
    store
}

#[test]
fn each_level_draws_the_items_it_owns_and_an_unknown_container_is_refused() {
    let store = shop();
    let repo = store.repo();

    let context = c4_context(&repo).unwrap();
    for id in ["arch/shop", "arch/buyer", "arch/pay"] {
        assert!(context.contains(id), "{id} missing:\n{context}");
    }
    let container = c4_container(&repo, None).unwrap();
    for id in ["arch/shop/back/api", "arch/shop/back/db", "arch/shop/web/site"] {
        assert!(container.contains(id), "{id} missing:\n{container}");
    }
    let component = c4_component(&repo, "arch/shop/back/api").unwrap();
    for id in ["arch/shop/back/api/orders", "arch/shop/back/api/routes"] {
        assert!(component.contains(id), "{id} missing:\n{component}");
    }
    assert!(c4_component(&repo, "arch/nope").is_err());
}
