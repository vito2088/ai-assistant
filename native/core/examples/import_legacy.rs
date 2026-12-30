//! Explicit local migration. The desktop application never launches this example.
use assistant_core::Store;
fn main() -> anyhow::Result<()> {
    anyhow::ensure!(
        std::env::args().nth(1).as_deref() == Some("--append"),
        "需要指定 --append"
    );
    let store = Store::open()?;
    let importer = store
        .legacy_importer()
        .ok_or_else(|| anyhow::anyhow!("未找到旧版数据库"))?;
    println!("{}", importer.run(true)?);
    Ok(())
}
