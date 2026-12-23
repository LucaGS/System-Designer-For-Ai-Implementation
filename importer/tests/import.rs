//! Prüft ganze Importe, auch gegen das Schema, das der Server beim Speichern verwendet.

use importer::analyze;
use importer::source::Repo;
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn import(files: &[(&str, &str)]) -> (Value, Vec<String>) {
    let import = analyze(&Repo::from_files("demo", files.iter().copied()));
    let design = serde_json::to_value(&import.design).unwrap();
    check(&design);
    (design, import.warnings)
}

/// Form nach Schema, eindeutige IDs, gültige Verweise und passende Zähler.
fn check(design: &Value) {
    let schema: Value =
        serde_json::from_str(include_str!("../../schema/design.schema.json")).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    let errors: Vec<_> = validator
        .iter_errors(design)
        .map(|e| format!("{}: {e}", e.instance_path()))
        .collect();
    assert_eq!(errors, Vec::<String>::new());

    let ids = |key: &str| -> BTreeSet<&str> {
        let list = design[key].as_array().unwrap();
        let ids: BTreeSet<_> = list
            .iter()
            .map(|item| item["id"].as_str().unwrap())
            .collect();
        assert_eq!(ids.len(), list.len());
        ids
    };
    let elements = ids("elements");
    for relation in design["relations"].as_array().unwrap() {
        assert!(elements.contains(relation["from"].as_str().unwrap()));
        assert!(elements.contains(relation["to"].as_str().unwrap()));
    }
    for element in design["elements"].as_array().unwrap() {
        if let Some(parent) = element["parent"].as_str() {
            assert!(elements.contains(parent));
        }
        for (prefix, key) in [("OP", "operations"), ("F", "fields")] {
            let prefix = format!("{prefix}-{}", &element["id"].as_str().unwrap()[3..]);
            let parts = element[key].as_array().cloned().unwrap_or_default();
            for (i, part) in parts.iter().enumerate() {
                assert_eq!(part["id"], format!("{prefix}.{}", i + 1));
            }
            assert_eq!(
                design["counters"][prefix].as_u64().unwrap_or(0) as usize,
                parts.len()
            );
        }
    }
    for (prefix, key) in [("EL", "elements"), ("REL", "relations"), ("Q", "questions")] {
        let count = ids(key).len();
        assert_eq!(
            design["counters"][prefix].as_u64().unwrap_or(0) as usize,
            count
        );
    }
}

fn element<'a>(design: &'a Value, name: &str) -> &'a Value {
    let mut elements = design["elements"].as_array().unwrap().iter();
    elements
        .find(|element| element["name"] == name)
        .unwrap_or_else(|| panic!("{name} fehlt"))
}

fn operations(design: &Value, name: &str) -> Vec<String> {
    let operations = element(design, name)["operations"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    operations
        .iter()
        .map(|operation| operation["name"].as_str().unwrap().into())
        .collect()
}

/// Felder ohne ihre IDs, die `check` schon prüft.
fn fields(design: &Value, name: &str) -> Value {
    let mut fields = element(design, name)["fields"].clone();
    for field in fields.as_array_mut().unwrap() {
        field.as_object_mut().unwrap().remove("id");
    }
    fields
}

/// Was in einem Baustein liegt.
fn inside(design: &Value, name: &str) -> Vec<String> {
    let parent = &element(design, name)["id"];
    let elements = design["elements"].as_array().unwrap().iter();
    elements
        .filter(|element| element["parent"] == *parent)
        .map(|element| element["name"].as_str().unwrap().into())
        .collect()
}

/// Beziehungen als `Von art Nach` oder `Von art Nach 1:n`.
fn relations(design: &Value) -> Vec<String> {
    let name = |id: &Value| {
        let elements = design["elements"].as_array().unwrap();
        elements
            .iter()
            .find(|element| element["id"] == *id)
            .unwrap()["name"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let relations = design["relations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|relation| {
            let text = format!(
                "{} {} {} {}",
                name(&relation["from"]),
                relation["kind"].as_str().unwrap(),
                name(&relation["to"]),
                relation["cardinality"].as_str().unwrap_or_default()
            );
            text.trim().to_string()
        });
    relations.collect()
}

const WEB_PROJECT: &str = r#"<Project Sdk="Microsoft.NET.Sdk.Web">
  <PropertyGroup><TargetFramework>net8.0</TargetFramework></PropertyGroup>
  <ItemGroup>
    <PackageReference Include="Microsoft.EntityFrameworkCore" Version="8.0.0" />
    <PackageReference Include="Npgsql.EntityFrameworkCore.PostgreSQL" Version="8.0.0" />
  </ItemGroup>
</Project>"#;

#[test]
fn imports_dotnet_with_react() {
    let (design, warnings) = import(&[
        ("README.md", "# Demo\n\nVerwaltet die Bäume einer Stadt."),
        ("backend/Api.csproj", WEB_PROJECT),
        (
            "backend/Data/AppDbContext.cs",
            "public class AppDbContext : DbContext { public DbSet<Tree> Trees { get; set; } public DbSet<Area> Areas { get; set; } }",
        ),
        (
            "backend/Entities/Tree.cs",
            r#"
            /// <summary>Ein Baum mit Standort.</summary>
            [Index(nameof(Number), IsUnique = true)]
            public class Tree : BaseEntity
            {
                public int AreaId { get; set; }
                public int Number { get; set; }
                [MaxLength(80)] public string Species { get; set; } = "a } b";
                // public int Old { get; set; }
                public bool IsOld => Number > 3;
                [NotMapped] public string Label { get; set; }
            }"#,
        ),
        (
            "backend/Entities/BaseEntity.cs",
            "public abstract class BaseEntity { public int Id { get; set; } }",
        ),
        (
            "backend/Entities/Area.cs",
            "public class Area : BaseEntity { public string? Name { get; set; } public List<Tree> Trees { get; set; } = []; }",
        ),
        (
            "backend/Controllers/TreesController.cs",
            r#"
            [Route("api/[controller]")]
            [ApiController]
            public class TreesController(ITreeService trees) : ControllerBase
            {
                [HttpGet] public async Task<ActionResult<List<Tree>>> GetAll() { return Ok(new { a = "}" }); }
                [HttpPost("Create")]
                public async Task<ActionResult<Tree>>Create([FromBody] CreateTree request, CancellationToken token) { return Ok(); }
                [HttpDelete("{id:int}")] public IActionResult Delete(int id) => NoContent();
                public void Helper() { }
            }"#,
        ),
        (
            "backend/Program.cs",
            r#"var v1 = app.MapGroup("/v1"); v1.MapGet("/health", () => "ok");"#,
        ),
        (
            "frontend/package.json",
            r#"{"dependencies": {"react-dom": "^19.1.0"}}"#,
        ),
        (
            "frontend/src/api.ts",
            "const BASE = '/api/trees';\nfetch(`${BASE}/create`); fetch(`${API}/api/Trees/${tree.id}`, { method: 'DELETE' });",
        ),
    ]);
    assert_eq!(warnings, Vec::<String>::new());
    assert_eq!(
        design["project"]["goal"],
        "Verwaltet die Bäume einer Stadt."
    );
    assert_eq!(
        design["project"]["stack"],
        json!(["ASP.NET Core 8", "React 19", "EF Core", "PostgreSQL"])
    );
    assert_eq!(
        operations(&design, "backend"),
        [
            "GET /api/Trees",
            "POST /api/Trees/Create",
            "DELETE /api/Trees/{id}",
            "GET /v1/health"
        ]
    );
    let create = &element(&design, "backend")["operations"][1];
    assert_eq!(
        (&create["input"], &create["output"]),
        (&json!("CreateTree"), &json!("Tree"))
    );

    let tree = element(&design, "Tree");
    assert_eq!(tree["description"], "Ein Baum mit Standort.");
    assert_eq!(tree["origin"]["files"], json!(["backend/Entities/Tree.cs"]));
    assert_eq!(
        fields(&design, "Tree"),
        json!([
            {"name": "Id", "type": "int", "rule": "Primärschlüssel"},
            {"name": "AreaId", "type": "int", "rule": "verweist auf Area"},
            {"name": "Number", "type": "int", "rule": "eindeutig"},
            {"name": "Species", "type": "string", "rule": "höchstens 80 Zeichen"},
        ])
    );
    assert_eq!(
        relations(&design),
        [
            "frontend calls backend",
            "backend reads PostgreSQL",
            "backend writes PostgreSQL",
            "Tree references Area n:1",
        ]
    );
    assert_eq!(inside(&design, "PostgreSQL"), ["Area", "Tree"]);
}

#[test]
fn imports_spring() {
    let (design, warnings) = import(&[
        (
            "pom.xml",
            r#"<project xmlns="http://maven.apache.org/POM/4.0.0">
              <parent><artifactId>spring-boot-starter-parent</artifactId><version>3.4.1</version></parent>
              <artifactId>shop</artifactId>
              <dependencies>
                <dependency><artifactId>spring-boot-starter-web</artifactId></dependency>
                <dependency><artifactId>spring-boot-starter-data-jpa</artifactId></dependency>
                <dependency><artifactId>h2</artifactId><scope>runtime</scope></dependency>
                <dependency><artifactId>postgresql</artifactId></dependency>
              </dependencies>
            </project>"#,
        ),
        (
            "src/main/java/shop/Order.java",
            r#"package shop;
            import jakarta.persistence.*;
            /** Eine Bestellung. */
            @Entity
            @Table(name = "orders", indexes = {@Index(columnList = "number")})
            public class Order extends Base {
                @Column(nullable = false, unique = true, length = 20)
                private String number;
                private static final int MAX = 3;
                @ManyToOne(optional = false) @JoinColumn(name = "customer_id")
                private Customer customer;
                @Transient private String note;
                public String getNumber() { return number; }
                private Map<String, String> labels = new HashMap<>();
            }"#,
        ),
        (
            "src/main/java/shop/Base.java",
            "@MappedSuperclass public class Base { @Id private Long id; }",
        ),
        (
            "src/main/java/shop/Customer.java",
            r#"@Entity class Customer { @Id Long id; @OneToMany(mappedBy = "customer") private List<Order> orders; }"#,
        ),
        (
            "src/main/java/shop/OrderController.java",
            r#"package shop;
            @RequestMapping(value = "/api/orders", produces = "application/json")
            @RestController
            public class OrderController {
                private final OrderService orders;
                @GetMapping public List<Order> all() { return orders.all(); }
                @PostMapping(path = {"/new", "/create"}, consumes = "application/json")
                public ResponseEntity<Void>create(@Valid @RequestBody OrderRequest request) { return null; }
                @RequestMapping(value = "/{id:\\d+}", method = RequestMethod.DELETE)
                public void delete(@PathVariable long id) { }
            }"#,
        ),
    ]);
    assert_eq!(warnings, Vec::<String>::new());
    assert_eq!(
        design["project"]["stack"],
        json!(["Spring Boot 3", "Spring Data JPA", "PostgreSQL"])
    );
    assert_eq!(
        operations(&design, "demo"),
        [
            "GET /api/orders",
            "POST /api/orders/new",
            "POST /api/orders/create",
            "DELETE /api/orders/{id}"
        ]
    );
    assert_eq!(
        element(&design, "demo")["operations"][1]["input"],
        "OrderRequest"
    );
    assert_eq!(
        fields(&design, "Order"),
        json!([
            {"name": "id", "type": "Long", "rule": "Primärschlüssel"},
            {"name": "number", "type": "String", "rule": "Pflichtfeld, eindeutig, höchstens 20 Zeichen"},
            {"name": "labels", "type": "Map<String, String>"},
        ])
    );
    assert_eq!(element(&design, "Order")["description"], "Eine Bestellung.");
    let references: Vec<_> = relations(&design)
        .into_iter()
        .filter(|r| r.contains("references"))
        .collect();
    assert_eq!(references, ["Order references Customer n:1"]);
}

#[test]
fn imports_symfony() {
    let (design, _) = import(&[
        (
            "composer.json",
            r#"{"require": {"symfony/framework-bundle": "7.2.*", "doctrine/orm": "^3.3"}}"#,
        ),
        (
            "compose.yaml",
            "services:\n  database:\n    image: postgres:${VERSION:-16}-alpine\n",
        ),
        (
            "src/Entity/Plan.php",
            r#"<?php
            namespace App\Entity;
            use Doctrine\ORM\Mapping as ORM;
            #[ORM\Entity(repositoryClass: PlanRepository::class)]
            class Plan {
                #[ORM\Id] #[ORM\GeneratedValue] #[ORM\Column]
                private ?int $id = null;
                #[ORM\Column(length: 255)]
                private ?string $name = null;
                #[ORM\ManyToOne(inversedBy: 'plans')]
                private ?User $owner = null;
                public function getId(): ?int { return $this->id; }
            }"#,
        ),
        (
            "src/Entity/User.php",
            "<?php\nuse X;\n#[ORM\\Entity]\nclass User { #[ORM\\Id] #[ORM\\Column] private int $id; }",
        ),
        (
            "src/Controller/PlanController.php",
            r#"<?php
            use X;
            #[Route('/api/plans', name: 'plans_')]
            class PlanController {
                #[Route('/', methods: ['GET', 'HEAD'])]
                public function index() { }
                #[Route(path: '/{id}', methods: ['DELETE'])]
                public function delete() { }
            }"#,
        ),
    ]);
    assert_eq!(
        operations(&design, "demo"),
        [
            "GET /api/plans",
            "HEAD /api/plans",
            "DELETE /api/plans/{id}"
        ]
    );
    assert_eq!(
        relations(&design),
        [
            "demo reads PostgreSQL",
            "demo writes PostgreSQL",
            "Plan references User n:1",
        ]
    );
}

#[test]
fn imports_python_routes() {
    let (design, warnings) = import(&[
        (
            "api/requirements.txt",
            "fastapi==0.115.0\nsqlalchemy>=2\nanthropic\n",
        ),
        (
            "api/app/main.py",
            "from app.routers import users\nfrom app.items import router as items\napp = FastAPI()\napp.include_router(users.router, prefix=\"/users\")\napp.include_router(items, prefix='/items')\n\n@app.get(\"/health\")\ndef health() -> dict:\n    return {}\n",
        ),
        (
            "api/app/routers/users.py",
            "router = APIRouter(prefix=\"/v1\")\n\n@router.post(\"/{user_id}\", response_model=User)\nasync def create(user_id: int):\n    '''@router.get(\"/fake\")'''\n",
        ),
        (
            "api/app/items.py",
            "router = APIRouter()\n# @router.get(\"/old\")\n@router.get(\n    \"/all\",\n)\ndef all(q: str = \")\") -> list[Item]:\n    pass\n",
        ),
        (
            "legacy/pyproject.toml",
            "[project]\nname = \"legacy\"\ndependencies = [\"Flask>=3\"]\n",
        ),
        (
            "legacy/app.py",
            "bp = Blueprint('x', __name__, url_prefix='/x')\n@bp.route('/<int:id>', methods=['GET', 'PUT'])\ndef x(id): pass\n",
        ),
    ]);
    assert_eq!(
        operations(&design, "api"),
        ["GET /items/all", "GET /health", "POST /users/v1/{user_id}"]
    );
    assert_eq!(
        element(&design, "api")["operations"][0]["output"],
        "list[Item]"
    );
    assert_eq!(
        operations(&design, "legacy"),
        ["GET /x/{id}", "PUT /x/{id}"]
    );
    assert!(relations(&design).contains(&"api uses Claude API".to_string()));
    // Ein ORM ohne erkennbare Datenbank führt zu einer Frage statt zu einer Vermutung.
    assert_eq!(element(&design, "Datenbank")["kind"], "datastore");
    assert!(design["questions"].to_string().contains("Welche Datenbank"));
    assert!(
        warnings
            .iter()
            .any(|warning| warning.contains("SQLAlchemy"))
    );
}

#[test]
fn finds_pages_and_services_without_a_package() {
    let (design, _) = import(&[
        (
            "web/package.json",
            r#"{"devDependencies": {"@sveltejs/kit": "2"}}"#,
        ),
        ("web/src/routes/+page.svelte", "<h1>Hallo</h1>"),
        ("web/src/routes/orders/[id]/+page.svelte", "<h1>Hallo</h1>"),
        (
            "web/src/lib/api.ts",
            "export const load = () => fetch('https://api.my-shop.de/orders');",
        ),
        (
            "server/package.json",
            r#"{"dependencies": {"express": "5"}}"#,
        ),
        (
            "server/src/index.js",
            "app.get('/a', (req, res) => {});\nfetch(`https://api-free.deepl.com/v2/translate`);\nfetch('https://api.stripe.com/v1/charges');\n// fetch('https://api.old.com/')\nfetch('https://api.example.com/x');",
        ),
    ]);
    let names = |kind: &str| -> Vec<&str> {
        let elements = design["elements"].as_array().unwrap().iter();
        elements
            .filter(|element| element["kind"] == kind)
            .map(|element| element["name"].as_str().unwrap())
            .collect()
    };
    assert_eq!(names("module"), ["/", "/orders/{id}"]);
    assert_eq!(names("external"), ["Stripe", "api-free.deepl.com"]);
}

#[test]
fn imports_node_with_prisma() {
    let (design, warnings) = import(&[
        (
            "package.json",
            r#"{"private": true, "workspaces": ["apps/*"]}"#,
        ),
        (
            "apps/api/package.json",
            r#"{"dependencies": {"express": "^4.19", "@prisma/client": "6"}}"#,
        ),
        (
            "apps/api/src/index.ts",
            "import { users } from './routes/users';\nimport posts from './posts.js';\napp.use('/api/users', auth(), users);\napp.use('/posts', posts);\napp.get('/health', (req, res) => res.send('ok'));\naxios.get('/other', {});\n",
        ),
        (
            "apps/api/src/routes/users.ts",
            "export const users = Router();\nusers.get('/:id', show);\n// users.get('/old', show);\nusers.delete('/:id', remove);",
        ),
        (
            "apps/api/src/posts.ts",
            "const router = Router();\nrouter.post('/', create);\nexport default router;",
        ),
        (
            "apps/api/prisma/schema.prisma",
            "datasource db {\n  provider = \"postgresql\"\n}\nmodel User {\n  id Int @id\n  email String @unique\n  posts Post[]\n}\nmodel Post {\n  id Int @id\n  title String?\n  author User @relation(fields: [authorId], references: [id])\n  authorId Int\n  tags Tag[]\n}\nmodel Tag {\n  name String @id\n  posts Post[]\n}\n",
        ),
        (
            "apps/web/package.json",
            r#"{"devDependencies": {"svelte": "^5.0.0", "vite": "6"}}"#,
        ),
        (
            "apps/web/src/App.svelte",
            "<script>fetch(`/api/users/${id}`)</script>",
        ),
    ]);
    assert_eq!(warnings, Vec::<String>::new());
    assert_eq!(
        operations(&design, "api"),
        [
            "GET /health",
            "POST /posts",
            "GET /api/users/{id}",
            "DELETE /api/users/{id}"
        ]
    );
    assert_eq!(
        relations(&design),
        [
            "web calls api",
            "api reads PostgreSQL",
            "api writes PostgreSQL",
            "Post references User n:1",
            "Post references Tag n:m",
        ]
    );
    assert_eq!(inside(&design, "PostgreSQL"), ["User", "Post", "Tag"]);
}

#[test]
fn imports_axum_with_sql() {
    let (design, warnings) = import(&[
        (
            "server/Cargo.toml",
            "[package]\nname = \"server\"\n[dependencies]\naxum = \"0.8\"\nsqlx = { version = \"0.9\", features = [\"postgres\"] }\n",
        ),
        (
            "server/src/lib.rs",
            r#"fn app<'a>() -> Router {
                let designs = Router::new().route("/", get(list).post(create)).route("/{id}", axum::routing::delete(remove));
                let api = Router::new().route("/login", post(login)).merge(session).nest("/designs", designs);
                Router::new().route("/healthz", get(|| async { "ok" })).nest("/api", api)
            }"#,
        ),
        (
            "server/migrations/0001_init.sql",
            "-- Tabellen, Stand 1\nCREATE TABLE owners (id uuid PRIMARY KEY, name varchar(80) NOT NULL UNIQUE);\nCREATE TABLE IF NOT EXISTS \"designs\" (\n  id bigint NOT NULL,\n  owner_id uuid REFERENCES owners(id) ON DELETE CASCADE,\n  price numeric(10, 2) DEFAULT 0,\n  PRIMARY KEY (id)\n);\nCREATE TABLE tmp (id int);",
        ),
        (
            "server/migrations/0002_more.sql",
            "ALTER TABLE designs ADD COLUMN created_at timestamp with time zone NOT NULL, DROP COLUMN price;\nDROP TABLE tmp;",
        ),
    ]);
    assert_eq!(warnings, Vec::<String>::new());
    assert_eq!(
        operations(&design, "server"),
        [
            "GET /api/designs",
            "POST /api/designs",
            "DELETE /api/designs/{id}",
            "POST /api/login",
            "GET /healthz"
        ]
    );
    assert_eq!(
        fields(&design, "designs"),
        json!([
            {"name": "id", "type": "bigint", "rule": "Pflichtfeld, Primärschlüssel"},
            {"name": "owner_id", "type": "uuid", "rule": "verweist auf owners"},
            {"name": "created_at", "type": "timestamp with time zone", "rule": "Pflichtfeld"},
        ])
    );
    assert!(relations(&design).contains(&"designs references owners n:1".to_string()));
    assert!(
        design["elements"]
            .as_array()
            .unwrap()
            .iter()
            .all(|element| element["name"] != "tmp")
    );
}

#[test]
fn many_operations_become_modules() {
    let routes: String = ["trees", "areas"]
        .iter()
        .flat_map(|area| (0..6).map(move |i| format!("app.get('/api/{area}/{i}', show);\n")))
        .chain(["app.get('/health', show);\n".to_string()])
        .collect();
    let (design, _) = import(&[
        ("package.json", r#"{"dependencies": {"express": "4"}}"#),
        ("index.js", &routes),
    ]);
    assert_eq!(operations(&design, "demo"), ["GET /health"]);
    assert_eq!(inside(&design, "demo"), ["areas", "trees"]);
    assert_eq!(operations(&design, "trees").len(), 6);
}

#[test]
fn reports_what_it_does_not_understand() {
    let (design, warnings) = import(&[("notes.sql", "SELECT 1;"), ("package.json", "{ kaputt")]);
    assert_eq!(design["elements"], json!([]));
    assert_eq!(warnings.len(), 2);
    assert!(warnings[0].contains("package.json") && warnings[1].contains("keine Anwendung"));

    let (_, warnings) = import(&[
        (
            "go.mod",
            "module x\nrequire github.com/gin-gonic/gin v1.10.0\n",
        ),
        ("main.go", "package main\n"),
    ]);
    assert_eq!(
        warnings,
        ["Bei „demo“ wurden keine Schnittstellen erkannt."]
    );
}

#[test]
fn finds_the_code_behind_axum_routes() {
    let (design, _) = import(&[
        (
            "server/Cargo.toml",
            "[package]\nname = \"server\"\n[dependencies]\naxum = \"0.8\"\nreader = { path = \"../reader\" }\n",
        ),
        (
            "server/src/lib.rs",
            r#"fn app() -> Router {
                Router::new()
                    .route("/users", get(users::list).post(users::create))
                    .route("/users/{id}", delete(users::remove))
                    .route("/notes", get(notes::list).post(notes::create))
                    .route("/notes/{id}", get(notes::read).put(notes::update))
                    .route("/notes/{id}/tags", get(notes::tags))
                    .route("/notes/{id}/links", get(notes::links))
                    .route("/notes/{id}/files", get(notes::files))
                    .route("/notes/{id}/log", get(notes::log))
                    .route("/notes/{id}/x", get(notes::x))
                    .route("/mcp", any_service(mcp::service(server)).layer(key()))
            }"#,
        ),
        ("server/src/users.rs", ""),
        ("server/src/mcp.rs", ""),
        ("server/src/notes/mod.rs", ""),
        ("reader/Cargo.toml", "[package]\nname = \"reader\"\n"),
        // Zum Ausprobieren von Hand, eingebunden wird die Bibliothek.
        ("reader/src/main.rs", "fn main() {}"),
        ("reader/src/lib.rs", ""),
    ]);
    let files = |name: &str| {
        let elements = design["elements"].as_array().unwrap();
        let element = elements.iter().find(|element| element["name"] == name);
        element.map(|element| element["origin"]["files"].clone())
    };
    assert_eq!(files("reader"), None);
    assert_eq!(
        files("users"),
        Some(json!(["server/src/lib.rs", "server/src/users.rs"]))
    );
    assert_eq!(
        files("notes"),
        Some(json!(["server/src/lib.rs", "server/src/notes/mod.rs"]))
    );
    assert_eq!(operations(&design, "server"), ["ANY /mcp"]);
    assert_eq!(
        files("server"),
        Some(json!([
            "server/Cargo.toml",
            "server/src/lib.rs",
            "server/src/mcp.rs",
            "server/src/notes/mod.rs",
            "server/src/users.rs"
        ]))
    );
}
