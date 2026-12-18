// Every component alone, with sample data. Build and review components here
// (#/gallery) before stitching them into the flow. Add a section per component.
export function Gallery() {
  return (
    <main className="gallery">
      <h1>Gallery</h1>
      <section>
        <h2>Buttons</h2>
        <button type="button">Primary</button>{" "}
        <button type="button" disabled>
          Disabled
        </button>
      </section>
      <section>
        <h2>Thinking</h2>
        <p className="thinking">Thinking…</p>
      </section>
    </main>
  );
}
