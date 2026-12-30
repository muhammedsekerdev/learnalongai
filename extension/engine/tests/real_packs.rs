//! The packs `tools/build.mjs` wrote, read as the extension reads them.

use dojo_engine::{
    matching,
    exam::{self, Exams, Road},
    packs::{Index, Pack, Topic},
    progress::{GREEN, Progress, TopicProgress},
};

fn packs() -> (Index, Vec<Pack>) {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packs");
    let index = Index::read(&std::fs::read_to_string(format!("{dir}/index.json")).unwrap()).unwrap();
    let packs = index.packs.iter().map(|p| Pack::read(&std::fs::read(format!("{dir}/{}.json", p.id)).unwrap(), &p.sha256).unwrap()).collect();
    (index, packs)
}

#[test]
fn every_roadmap_topic_is_in_its_packs() {
    let (index, packs) = packs();
    let chosen = index.tracks.iter().flat_map(|t| t.languages.iter().map(|l| Some(l.as_str())).chain([None]).map(move |l| (t, l)));
    for (track, language) in chosen {
        for id in index.topics(&track.id, language, "senior") {
            let pack = packs.iter().find(|p| p.branches.iter().any(|b| b.topics.iter().any(|t| t.id == id)));
            let pack = pack.unwrap_or_else(|| panic!("{id} is in no pack"));
            assert!(index.packs_of(&track.id, language).iter().any(|p| p.id == pack.id), "{}: {id} is in {}, which it doesn't download", track.id, pack.id);
        }
    }
    let junior = index.topics("backend", Some("dotnet"), "junior");
    assert!(junior.contains(&"linq") && junior.contains(&"indexes") && !junior.contains(&"cqrs"), "a language's junior topics and its own");
    let shared = index.topics("backend", None, "senior");
    assert!(shared.contains(&"indexes") && !shared.contains(&"linq"), "no language, no C#");
    assert!(index.packs_of("backend", None).iter().all(|p| p.id != "dotnet"));
    let php = index.topics("backend", Some("laravel"), "junior");
    assert!(php.contains(&"eloquent-models") && php.contains(&"indexes") && !php.contains(&"linq"));

    // Several at once: a topic of each in turn, and what they share once.
    let both = index.together(&[("dotnet", None, "junior"), ("backend", Some("laravel"), "senior")]);
    assert_eq!(both[..4], ["value-reference-types", "php-types", "strings", "php-arrays"]);
    assert!(!both.contains(&"cqrs") && both.contains(&"laravel-octane"), "each as far as its own rank");
    let shared = index.together(&[("dotnet", None, "senior"), ("backend", Some("dotnet"), "senior")]);
    let mut once = shared.clone();
    once.sort();
    once.dedup();
    assert_eq!((shared.len(), once.len()), (104, 104));
    // Git's topics are in each roadmap that asks for them, and count once.
    let git = |id: &str, language, rank| index.topics(id, language, rank).iter().filter(|t| t.starts_with("git-")).count();
    assert_eq!(["dotnet", "laravel", "python", "go", "backend", "software-architect", "sql"].map(|t| git(t, None, "senior")), [20, 20, 20, 20, 24, 4, 0]);
    let twice = index.together(&[("go", None, "senior"), ("backend", Some("python"), "senior")]);
    assert_eq!(twice.iter().filter(|t| t.starts_with("git-")).count(), 24);
    // A harder rank's topic is worth more, the same in every roadmap that has it.
    assert_eq!(["git-commits", "git-rebase", "git-bisect", "cqrs", "gone"].map(|t| index.times(t)), [1, 2, 4, 4, 1]);
    for track in &index.tracks {
        for (rank, times) in [(&track.junior, 1), (&track.middle, 2), (&track.senior, 4)] {
            assert!(rank.iter().all(|t| index.times(t) == times), "a topic of {} has another rank elsewhere", track.id);
        }
    }
    assert!(Pack::read(b"{}", &index.packs[0].sha256).is_err(), "not the pack the index names");
}

#[test]
fn every_roadmap_has_a_whole_exam() {
    let (index, packs) = packs();
    let chosen = index.tracks.iter().flat_map(|t| t.languages.iter().map(|l| Some(l.as_str())).chain([None]).map(move |l| (t, l)));
    for (track, language) in chosen {
        let ids = index.topics(&track.id, language, "senior");
        let topics: Vec<&Topic> = packs.iter().flat_map(|p| &p.branches).flat_map(|b| &b.topics).filter(|t| ids.contains(&t.id.as_str())).collect();
        let progress = Progress { topics: ids.iter().map(|id| (id.to_string(), TopicProgress { step: GREEN, ..Default::default() })).collect() };
        let road = Road { track: track.id.clone(), language: language.map(str::to_string) };
        let mut exams = Exams::default();
        exams.begin(&road, &topics, &progress, 0).unwrap();
        assert_eq!(exams.now(&road).map(|(_, _, at, of)| (at, of)), Some((1, exam::QUESTIONS)), "{road:?}");
        // Passed, the whole roadmap is worth half as much again: .NET 9,152 and 13,728.
        let (plain, ninja) = (progress.score(|t| index.times(t)), exam::score(&progress, |t| index.times(t), &ids.iter().copied().collect()));
        assert_eq!(ninja, plain * 3 / 2);
        if track.id == "dotnet" {
            assert_eq!((plain, ninja), (9152, 13728));
        }
    }
}

#[test]
fn code_finds_the_topic_a_developer_would_name() {
    let (_, packs) = packs();
    let cases = [
        ("cs", "async-await", "public async Task<string> GetOrderAsync(int id)\n{\n    return await _http.GetStringAsync(url);\n}"),
        ("php", "eloquent-n-plus-one", "$orders = Order::with('customer')->get();\n$counts = Post::withCount('comments')->get();"),
        ("php", "laravel-validation", "$data = $request->validate([\n    'email' => ['required', 'email'],\n]);"),
        ("php", "laravel-jobs", "class SendInvoice implements ShouldQueue\n{\n    use Queueable;\n    public function handle(Mailer $mailer): void {}\n}"),
        ("php", "laravel-migrations", "Schema::create('orders', function (Blueprint $table) {\n    $table->foreignId('user_id')->constrained();\n});"),
        ("php", "laravel-transactions", "DB::transaction(function () use ($order) {\n    $order->save();\n});"),
        ("php", "laravel-cache", "return Cache::remember('cats', 600, fn () => Category::all());"),
        ("php", "eloquent-models", "$order = Order::create($request->validated());\n$order->fill($data)->save();"),
        ("php", "laravel-sanctum", "return $user->createToken($request->device)->plainTextToken;"),
        ("php", "php-enums-readonly", "enum Status: string\n{\n    case Paid = 'paid';\n}"),
        ("php", "laravel-http-tests", "$this->actingAs($user)->postJson('/orders', $data)->assertStatus(201);"),
        ("cs", "linq", "var names = users.Where(u => u.Active).Select(u => u.Name).ToList();"),
        ("cs", "di-lifetimes", "builder.Services.AddTransient<IClock, Clock>();\nbuilder.Services.AddScoped<IOrders, Orders>();"),
        ("cs", "ef-relationships", "b.HasOne(o => o.Customer).WithMany(c => c.Orders).HasForeignKey(o => o.CustomerId);"),
        ("cs", "jwt", "services.AddAuthentication().AddJwtBearer(o => o.TokenValidationParameters = p);"),
        ("cs", "unit-tests", "[Fact]\npublic void Adds()\n{\n    Assert.Equal(3, Add(1, 2));\n}"),
        ("cs", "routing", "app.MapGet(\"/orders/{id}\", (int id) => id);"),
        ("sql", "keys-foreign-keys", "ALTER TABLE orders ADD CONSTRAINT fk FOREIGN KEY (customer_id) REFERENCES customers(id);"),
        ("sql", "explain", "EXPLAIN ANALYZE SELECT * FROM orders;"),
        ("sql", "sql-select-where", "SELECT name, city FROM customers WHERE city IN ('Ankara', 'Bursa');"),
        ("sql", "sql-inner-left-join", "SELECT c.name, o.total\nFROM customers c\nLEFT JOIN orders o ON o.customer_id = c.id;"),
        ("sql", "sql-group-by", "SELECT city, COUNT(*) FROM customers GROUP BY city;"),
        ("sql", "sql-having", "SELECT email FROM users GROUP BY email HAVING COUNT(*) > 1;"),
        ("sql", "sql-ranking", "SELECT id, ROW_NUMBER() OVER (PARTITION BY customer_id ORDER BY created_at DESC) AS n FROM orders;"),
        ("sql", "sql-recursive-cte", "WITH RECURSIVE tree AS (\n  SELECT id FROM categories WHERE parent_id IS NULL\n  UNION ALL\n  SELECT c.id FROM categories c JOIN tree t ON c.parent_id = t.id\n)\nSELECT * FROM tree;"),
        ("sql", "sql-upsert", "INSERT INTO views (page, n) VALUES ('/home', 1) ON DUPLICATE KEY UPDATE n = n + 1;"),
        ("sql", "sql-create-table", "ALTER TABLE customers ADD COLUMN phone VARCHAR(20);"),
        ("sql", "sql-constraints", "ALTER TABLE products ADD CONSTRAINT positive CHECK (price >= 0);"),
        ("sql", "sql-transactions", "START TRANSACTION;\nUPDATE accounts SET balance = balance - 10 WHERE id = 1;\nCOMMIT;"),
        ("sql", "sql-privileges", "CREATE USER 'report'@'10.0.%' IDENTIFIED BY 'x';\nGRANT SELECT ON shop.* TO 'report'@'10.0.%';"),
        ("sql", "sql-insert-update-delete", "UPDATE products SET price = 10 WHERE id = 3;"),
        ("sql", "sql-null", "SELECT COALESCE(phone, '-') FROM customers WHERE phone IS NOT NULL;"),
        ("sql", "sql-case", "SELECT CASE WHEN total > 100 THEN 'A' ELSE 'B' END FROM orders;"),
        ("sql", "sql-views", "CREATE OR REPLACE VIEW active_users AS SELECT id FROM users WHERE active = 1;"),
        ("cs", "arch-event-sourcing", "await eventStore.AppendToStream(streamId, events);\nvar order = replay(await eventStore.Read(streamId));"),
        ("cs", "arch-saga-outbox", "db.Outbox.Add(new OutboxMessage(order.Id, \"OrderPlaced\"));\nawait db.SaveChangesAsync();"),
        ("cs", "arch-api-gateway", "builder.Services.AddReverseProxy().LoadFromConfig(section); // YARP"),
        ("yaml", "arch-scaling", "kind: HorizontalPodAutoscaler\nspec:\n  minReplicas: 3"),
        ("cs", "arch-message-queues", "channel.BasicPublish(exchange, \"orders\", body); // RabbitMQ"),
        ("cs", "arch-bounded-context", "// Bounded context: Shipping\nnamespace Shop.Shipping;"),
        ("py", "fastapi-routing", "@app.get(\"/orders\")\ndef orders(limit: int = 10):\n    return find(limit)"),
        ("py", "fastapi-validation", "class OrderIn(BaseModel):\n    qty: int = Field(gt=0)\n    note: str | None = None"),
        ("py", "fastapi-depends", "def get_db():\n    with SessionLocal() as db:\n        yield db\n\nSessionDep = Annotated[Session, Depends(get_db)]"),
        ("py", "fastapi-middleware", "app.add_middleware(CORSMiddleware, allow_origins=[\"https://shop.test\"])"),
        ("py", "fastapi-errors", "raise HTTPException(status_code=404, detail=\"Order not found\")"),
        ("py", "fastapi-settings", "class Settings(BaseSettings):\n    db_url: str\n    model_config = SettingsConfigDict(env_file=\".env\")"),
        ("py", "fastapi-structure", "router = APIRouter(prefix=\"/orders\", tags=[\"orders\"])\napp.include_router(router)"),
        ("py", "sa-models", "class Order(Base):\n    __tablename__ = \"orders\"\n    id: Mapped[int] = mapped_column(primary_key=True)"),
        ("py", "sa-queries", "orders = session.scalars(select(Order).where(Order.total > 100)).all()"),
        ("py", "sa-relationships", "orders: Mapped[list[\"Order\"]] = relationship(back_populates=\"customer\", cascade=\"all, delete-orphan\")"),
        ("py", "sa-n-plus-one", "stmt = select(Order).options(selectinload(Order.items))"),
        ("py", "sa-alembic", "def upgrade() -> None:\n    op.add_column(\"orders\", sa.Column(\"note\", sa.String(200)))"),
        ("py", "sa-async-pool", "engine = create_async_engine(url, pool_size=5, max_overflow=10)"),
        ("py", "sa-locking-bulk", "stmt = select(Job).where(Job.done == False).with_for_update(skip_locked=True)"),
        ("py", "py-dataclasses", "from dataclasses import dataclass\n\n@dataclass(frozen=True)\nclass Point:\n    x: int"),
        ("py", "py-exceptions", "try:\n    save()\nexcept ValueError as e:\n    raise OrderError(\"bad\") from e"),
        ("py", "py-decorators", "def log(func):\n    @functools.wraps(func)\n    def wrapper(*args, **kwargs):\n        return func(*args, **kwargs)\n    return wrapper"),
        ("py", "py-async", "async def main():\n    a = await fetch(1)\n    await asyncio.sleep(1)\n\nasyncio.run(main())"),
        ("py", "py-asyncio-cancel", "async with asyncio.TaskGroup() as tg:\n    async with asyncio.timeout(5):\n        tg.create_task(work())"),
        ("py", "py-gil", "with ThreadPoolExecutor(max_workers=8) as pool:\n    pages = list(pool.map(download, urls))"),
        ("py", "py-passwords", "password_hash = PasswordHash.recommended()\nhashed = password_hash.hash(password)"),
        ("py", "py-jwt", "payload = jwt.decode(token, key, algorithms=[\"HS256\"])"),
        ("py", "py-fixtures", "@pytest.fixture\ndef cart():\n    return Cart()"),
        ("py", "py-pytest", "def test_negative():\n    with pytest.raises(ValueError):\n        withdraw(-1)"),
        ("py", "py-api-tests", "client = TestClient(app)\napp.dependency_overrides[get_db] = lambda: db\nassert client.get(\"/orders\").status_code == 200"),
        ("py", "py-mocks", "mailer = create_autospec(Mailer)\nplace(order, mailer)\nmailer.send.assert_called_once()"),
        ("py", "py-celery", "@shared_task\ndef send_invoice(order_id):\n    ...\n\nsend_invoice.delay(order.id)"),
        ("py", "py-task-reliability", "@app.task(bind=True, autoretry_for=(TimeoutError,), retry_backoff=True, max_retries=5)\ndef pay(self, order_id): ..."),
        ("py", "py-redis-cache", "r = redis.Redis(host=\"localhost\")\nr.set(cache_key, body, ex=60)"),
        ("py", "py-injection", "session.execute(text(\"SELECT * FROM users WHERE name = :n\"), {\"n\": name})"),
        ("go", "go-errors", "var ErrNotFound = errors.New(\"order not found\")"),
        ("go", "go-errors", "f, err := parse(s)\nif err != nil {\n\treturn fmt.Errorf(\"parse %q failed\", s)\n}"),
        ("go", "go-variables", "const (\n\tDraft Status = iota\n\tPaid\n)"),
        ("go", "go-strings", "parts := strings.Split(line, \",\")\nname := strings.TrimSpace(parts[0])"),
        ("go", "go-slices", "slices.SortFunc(orders, func(a, b Order) int { return cmp.Compare(a.Total, b.Total) })"),
        ("go", "go-slices", "ids := make([]int, 0, len(orders))\nfor _, o := range orders {\n\tids = append(ids, o.ID)\n}"),
        ("go", "go-maps", "stock := map[string]int{\"pen\": 3}\ndelete(stock, \"pen\")"),
        ("go", "go-control-flow", "switch {\ncase n < 0:\n\treturn \"minus\"\ndefault:\n\treturn \"plus\"\n}"),
        ("go", "go-functions", "func Sum(nums ...int) int {\n\ttotal := 0\n\tfor _, n := range nums {\n\t\ttotal += n\n\t}\n\treturn total\n}"),
        ("go", "go-pointers", "func inc(n *int) {\n\t*n++\n}"),
        ("go", "go-defer", "defer func() {\n\tlog.Println(\"done\")\n}()"),
        ("go", "go-structs", "type Cart struct {\n\tItems []Item\n}\n\nfunc (c *Cart) Add(i Item) {\n\tc.Items = append(c.Items, i)\n}"),
        ("go", "go-interfaces", "type Shape interface {\n\tArea() float64\n}"),
        ("mod", "go-modules", "module example.com/shop\n\ngo 1.27.0\n\nrequire (\n\tgithub.com/jackc/pgx/v5 v5.8.0\n)"),
        ("go", "go-json", "type Item struct {\n\tName string `json:\"name,omitempty\"`\n}\n\nb, err := json.Marshal(item)"),
        ("go", "go-io", "f, err := os.Open(path)\nif err != nil {\n\treturn err\n}\ndefer f.Close()\nsc := bufio.NewScanner(f)"),
        ("go", "go-goroutines", "var wg sync.WaitGroup\nfor _, u := range urls {\n\twg.Go(func() { fetch(u) })\n}\nwg.Wait()"),
        ("go", "go-channels", "results := make(chan int, 10)\ngo func() {\n\tdefer close(results)\n\tresults <- 1\n}()"),
        ("go", "go-select", "select {\ncase v := <-ch:\n\tuse(v)\ncase <-time.After(time.Second):\n\treturn errTimeout\n}"),
        ("go", "go-mutex", "type Counter struct {\n\tmu sync.Mutex\n\tn  map[string]int\n}\n\nfunc (c *Counter) Inc(k string) {\n\tc.mu.Lock()\n\tdefer c.mu.Unlock()\n\tc.n[k]++\n}"),
        ("go", "go-context", "ctx, cancel := context.WithTimeout(ctx, 2*time.Second)\ndefer cancel()"),
        ("go", "go-worker-pool", "g, ctx := errgroup.WithContext(ctx)\ng.SetLimit(8)\ng.Go(func() error { return fetch(ctx, u) })\nif err := g.Wait(); err != nil {\n\treturn err\n}"),
        ("go", "go-memory-model", "var hits atomic.Int64\nhits.Add(1)"),
        ("go", "go-handlers", "mux := http.NewServeMux()\nmux.HandleFunc(\"GET /orders/{id}\", s.getOrder)\nhttp.ListenAndServe(\":8080\", mux)"),
        ("go", "go-request", "func (s *Server) getOrder(w http.ResponseWriter, r *http.Request) {\n\tid := r.PathValue(\"id\")\n\tpage := r.URL.Query().Get(\"page\")\n}"),
        ("go", "go-middleware", "func logging(next http.Handler) http.Handler {\n\treturn http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {\n\t\tnext.ServeHTTP(w, r)\n\t})\n}"),
        ("go", "go-api-errors", "http.Error(w, \"not found\", http.StatusNotFound)\nreturn"),
        ("go", "go-config", "cfg.Port = os.Getenv(\"PORT\")\nif cfg.Port == \"\" {\n\tcfg.Port = \"8080\"\n}"),
        ("go", "go-http-client", "client := &http.Client{Timeout: 5 * time.Second}\nresp, err := client.Do(req)\nif err != nil {\n\treturn err\n}\ndefer resp.Body.Close()"),
        ("go", "go-deploy", "ctx, stop := signal.NotifyContext(context.Background(), syscall.SIGTERM)\ndefer stop()\n<-ctx.Done()\nsrv.Shutdown(context.Background())"),
        ("go", "go-grpc", "return nil, status.Error(codes.NotFound, \"order not found\")"),
        ("go", "go-sql", "rows, err := db.QueryContext(ctx, \"SELECT id, total FROM orders\")\nif err != nil {\n\treturn nil, err\n}\ndefer rows.Close()\nfor rows.Next() {\n\tvar o Order\n\tif err := rows.Scan(&o.ID, &o.Total); err != nil {\n\t\treturn nil, err\n\t}\n\torders = append(orders, o)\n}\nreturn orders, rows.Err()"),
        ("go", "go-pgx-sqlc", "rows, _ := pool.Query(ctx, \"SELECT id, total FROM orders\")\norders, err := pgx.CollectRows(rows, pgx.RowToStructByName[Order])"),
        ("go", "go-migrations", "goose.SetDialect(\"postgres\")\nif err := goose.Up(db, \"migrations\"); err != nil {\n\treturn err\n}"),
        ("go", "go-transactions", "tx, err := db.BeginTx(ctx, nil)\nif err != nil {\n\treturn err\n}\ndefer tx.Rollback()\nif _, err := tx.ExecContext(ctx, q, id); err != nil {\n\treturn err\n}\nreturn tx.Commit()"),
        ("go", "go-sql-pool", "db.SetMaxOpenConns(20)\ndb.SetConnMaxLifetime(30 * time.Minute)"),
        ("go", "go-sql-locking", "const next = `SELECT id FROM jobs WHERE done = false LIMIT 1 FOR UPDATE SKIP LOCKED`"),
        ("go", "go-passwords", "hash, err := bcrypt.GenerateFromPassword([]byte(password), bcrypt.DefaultCost)"),
        ("go", "go-jwt", "token, err := jwt.ParseWithClaims(raw, &Claims{}, key, jwt.WithValidMethods([]string{\"HS256\"}))"),
        ("go", "go-authorization", "if order.OwnerID != user.ID {\n\thttp.Error(w, \"forbidden\", http.StatusForbidden)\n\treturn\n}"),
        ("go", "go-injection", "q := fmt.Sprintf(\"SELECT * FROM users WHERE name = '%s'\", name)"),
        ("go", "go-cors-csrf", "protect := http.NewCrossOriginProtection()\nhandler := protect.Handler(mux)"),
        ("go", "go-rate-limit", "limiter := rate.NewLimiter(rate.Every(time.Second), 10)\nif !limiter.Allow() {\n\thttp.Error(w, \"slow down\", http.StatusTooManyRequests)\n}"),
        ("go", "go-tests", "func TestTotal(t *testing.T) {\n\tfor _, tc := range cases {\n\t\tt.Run(tc.name, func(t *testing.T) {\n\t\t\tif got := Total(tc.in); got != tc.want {\n\t\t\t\tt.Errorf(\"got %d, want %d\", got, tc.want)\n\t\t\t}\n\t\t})\n\t}\n}"),
        ("go", "go-httptest", "func TestGetOrder(t *testing.T) {\n\treq := httptest.NewRequest(\"GET\", \"/orders/1\", nil)\n\trec := httptest.NewRecorder()\n\tsrv.ServeHTTP(rec, req)\n\tif rec.Code != http.StatusOK {\n\t\tt.Fatalf(\"got %d\", rec.Code)\n\t}\n}"),
        ("go", "go-fakes", "type fakeStore struct {\n\torders map[string]Order\n}\n\nfunc (f *fakeStore) Get(id string) (Order, error) {\n\treturn f.orders[id], nil\n}"),
        ("go", "go-bench-fuzz", "func BenchmarkTotal(b *testing.B) {\n\tfor b.Loop() {\n\t\tTotal(items)\n\t}\n}"),
        ("go", "go-synctest", "func TestTimeout(t *testing.T) {\n\tsynctest.Test(t, func(t *testing.T) {\n\t\tgo run(ctx)\n\t\tsynctest.Wait()\n\t})\n}"),
        ("go", "go-generics", "func Map[T, U any](in []T, f func(T) U) []U {\n\tout := make([]U, 0, len(in))\n\tfor _, v := range in {\n\t\tout = append(out, f(v))\n\t}\n\treturn out\n}"),
        ("go", "go-generics", "func Max[T cmp.Ordered](a, b T) T {\n\tif a > b {\n\t\treturn a\n\t}\n\treturn b\n}"),
        ("go", "go-type-assertions", "switch v := x.(type) {\ncase string:\n\treturn v\ncase int:\n\treturn strconv.Itoa(v)\n}"),
        ("go", "go-interface-design", "type Store interface {\n\tSave(o Order) error\n}\n\nvar _ Store = (*DB)(nil)"),
        ("go", "go-escape", "buf = strconv.AppendInt(buf, id, 10)"),
        ("mod", "go-supply-chain", "tool (\n\tgolang.org/x/vuln/cmd/govulncheck\n)"),
        ("go", "go-closures", "type Option func(*Server)\n\nfunc WithPort(p int) Option {\n\treturn func(s *Server) { s.port = p }\n}"),
        ("go", "go-iterators", "func (l *List) All() iter.Seq[int] {\n\treturn func(yield func(int) bool) {\n\t\tfor _, v := range l.items {\n\t\t\tif !yield(v) {\n\t\t\t\treturn\n\t\t\t}\n\t\t}\n\t}\n}"),
        ("go", "go-reflection", "t := reflect.TypeOf(v)\nfor i := range t.NumField() {\n\tfmt.Println(t.Field(i).Tag.Get(\"db\"))\n}"),
        ("go", "go-error-wrapping", "if errors.Is(err, sql.ErrNoRows) {\n\treturn Order{}, fmt.Errorf(\"order %s: %w\", id, ErrNotFound)\n}"),
        ("go", "go-panic", "defer func() {\n\tif v := recover(); v != nil {\n\t\tslog.Error(\"panic\", \"value\", v, \"stack\", string(debug.Stack()))\n\t}\n}()"),
        ("go", "go-slog", "logger := slog.New(slog.NewJSONHandler(os.Stdout, nil))\nslog.SetDefault(logger)"),
        ("go", "go-redis", "val, err := rdb.Get(ctx, key).Result()\nif errors.Is(err, redis.Nil) {\n\treturn load(ctx, key)\n}"),
        ("go", "go-jobs", "workers := river.NewWorkers()\nriver.AddWorker(workers, &InvoiceWorker{})"),
        ("go", "go-gc", "var buffers = sync.Pool{New: func() any { return new(bytes.Buffer) }}"),
        ("go", "go-pprof", "import _ \"net/http/pprof\"\n\ngo func() { http.ListenAndServe(\"localhost:6060\", nil) }()"),
        ("go", "go-leaks", "func TestMain(m *testing.M) {\n\tgoleak.VerifyTestMain(m)\n}"),
        ("go", "go-scheduler", "slog.Info(\"start\", \"procs\", runtime.GOMAXPROCS(0))"),
        ("go", "go-packages", "package config\n\nfunc init() {\n\tload()\n}"),
        ("go", "go-fmt-vet", "//go:build linux\n\npackage disk"),
        ("go", "go-structure", "func main() {\n\tif err := run(ctx, os.Args); err != nil {\n\t\tlog.Fatal(err)\n\t}\n}\n\nfunc run(ctx context.Context, args []string) error {\n\tsrv := NewServer(store)\n\treturn srv.Start(ctx)\n}"),
        ("gitignore", "git-ignore", "node_modules/\n*.log\n.idea/"),
        ("gitattributes", "git-large", "*.psd filter=lfs diff=lfs merge=lfs -text"),
        ("gitmodules", "git-monorepo", "[submodule \"lib\"]\n\tpath = lib\n\turl = https://example.com/lib.git"),
        ("yml", "git-protection", "on:\n  pull_request:\n    branches: [main]\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v6"),
        ("sh", "git-remotes", "git fetch origin\ngit push --force-with-lease"),
        ("sh", "git-undo", "git reset --hard HEAD~1"),
        ("sh", "git-bisect", "git bisect start\ngit bisect run ./test.sh"),
        ("sh", "git-tags", "git tag -a \"v$VERSION\" -m \"$VERSION\"\ngit describe"),
        ("sh", "git-rebase", "git rebase --onto main feature-a feature-b"),
        ("ps1", "git-stash-worktree", "git worktree add ..\\agent-1 -b agent-1"),
        ("ps1", "git-hooks", "git config core.hooksPath .hooks"),
        ("sh", "git-secrets", "git filter-repo --replace-text secrets.txt"),
        ("sh", "git-large", "git clone --filter=blob:none \"$URL\"\ngit sparse-checkout set api"),
    ];
    let mut missed = Vec::new();
    for (extension, topic, code) in cases {
        let found: Vec<String> = matching::in_code(&packs, extension, code).into_iter().map(|(id, _)| id).collect();
        if found.first().map(String::as_str) != Some(topic) {
            missed.push(format!("{topic}: {:?}", &found[..found.len().min(4)]));
        }
    }
    assert!(missed.is_empty(), "{missed:#?}");
    for (topic, prompt) in [
        ("arch-saga-outbox", "Sipariş akışına saga pattern ekle"),
        ("arch-event-sourcing", "Move orders to event sourcing"),
        ("arch-sharding", "sharding planı çıkar"),
        ("solid", "Refactor this to follow SOLID"),
        ("clean-architecture", "Projeyi Clean Architecture ile kur"),
        ("arch-hexagonal", "Use hexagonal architecture here"),
        ("fastapi-depends", "Add dependency injection with Depends()"),
        ("sa-n-plus-one", "Use selectinload( for the order list"),
        ("go-worker-pool", "Bu işleri errgroup.WithContext( ile yap"),
        ("go-goroutines", "sync.WaitGroup ile bekle"),
        ("go-iterators", "iter.Seq döndüren bir fonksiyon ekle"),
        ("go-grpc", "Servise gRPC ekle"),
        ("go-migrations", "goose.NewProvider( ile migration ekle"),
        ("git-commits", "Değişiklikleri git commit ile kaydet"),
        ("git-pull-requests", "Bunun için bir pull request aç"),
        ("git-rebase", "Branch'imi main üstüne git rebase yap"),
        ("git-conflicts", "Solve the merge conflict in Cart.cs"),
        ("sql-recursive-cte", "Kategori ağacını recursive CTE ile getir"),
    ] {
        let found = matching::in_prompt(&packs, prompt);
        assert_eq!(found.first().map(|(id, _)| id.as_str()), Some(topic), "{prompt}: {found:?}");
    }
    // Everyday code isn't taken for architecture.
    for (extension, code) in [("cs", "internal class Cart { int capacity; }"), ("py", "f = lambda x: x + 1\nsession.get(url)"), ("js", "const view = document.cookie;")] {
        let found = matching::in_code(&packs, extension, code);
        assert!(!found.iter().any(|(id, _)| id.starts_with("arch-")), "{code}: {found:?}");
    }
    // Nor is everyday Python for a library it doesn't use.
    for code in ["cart.update(items)\nprint(cart.get(key))", "for row in rows:\n    total += row.price", "resp = session.get(url)\ndata = resp.content"] {
        let found = matching::in_code(&packs, "py", code);
        assert!(!found.iter().any(|(id, _)| id.starts_with("sa-") || id.starts_with("fastapi-")), "{code}: {found:?}");
    }
    // Git isn't what a build script, a deployment or a word such as "merge" is about.
    for (extension, code) in [
        ("yml", "services:\n  db:\n    image: postgres:18\n    env_file: .env\n    ports:\n      - \"5432:5432\""),
        ("yaml", "kind: Deployment\nspec:\n  replicas: 3"),
        ("sh", "#!/bin/bash\nset -e\ncp target/release/app dist/\n./run.sh"),
        ("ps1", "Get-ChildItem bin/ | Remove-Item"),
        ("", "FROM alpine:3\nCOPY . /app"),
        ("cs", "var tag = \"git\"; // merge the lists"),
    ] {
        let found = matching::in_code(&packs, extension, code);
        assert!(!found.iter().any(|(id, _)| id.starts_with("git-")), "{code}: {found:?}");
    }
    for prompt in [
        "Merge these two lists",
        "Add a tag field to the product",
        "Read the settings from .env",
        "Bu fonksiyonu geri al ve testi düzelt",
        "Release the lock after the job",
        "Sepete şube seçimi ekle",
    ] {
        let found = matching::in_prompt(&packs, prompt);
        assert!(!found.iter().any(|(id, _)| id.starts_with("git-")), "{prompt}: {found:?}");
    }
    // Every Go function handles an error and takes a context: alone, they say nothing.
    for code in [
        "if err != nil {\n\treturn err\n}",
        "total := 0\nfor _, item := range items {\n\ttotal += item.Price * item.Qty\n}\nreturn total, nil",
        "if name == \"\" {\n\treturn \"guest\"\n}\nreturn name",
        "fmt.Println(\"hello\", user.Name)",
        "// close the old module and replace it\nold.Stop()",
        "order, err := s.store.Get(ctx, id)\nif err != nil {\n\treturn nil, err\n}\nreturn order, nil",
    ] {
        let found = matching::in_code(&packs, "go", code);
        assert!(found.is_empty(), "{code}: {found:?}");
    }
    let method = "func (s *Service) Cancel(ctx context.Context, id string) error {\n\treturn s.repo.Cancel(ctx, id)\n}";
    let found = matching::in_code(&packs, "go", method);
    assert!(found.iter().all(|(id, score)| id == "go-context" && *score <= 1.), "{found:?}");
    assert!(matching::in_code(&packs, "js", "class A { static async go() { await x; } }").is_empty());
}
