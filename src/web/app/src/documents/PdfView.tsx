// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// Loaded only when a PDF is opened: pdf.js is large.

import { Alert, Center, Loader } from "@mantine/core";
import { IconAlertCircle } from "@tabler/icons-react";
// The legacy build: the modern one needs JavaScript newer than most browsers
// have yet (such as Map.getOrInsertComputed), and without it the worker fails
// silently and the PDF never loads.
import {
  getDocument,
  GlobalWorkerOptions,
  type PDFDocumentProxy,
  type RenderTask,
} from "pdfjs-dist/legacy/build/pdf.mjs";
// The worker is part of our own build, served from this origin like the rest.
import workerUrl from "pdfjs-dist/legacy/build/pdf.worker.min.mjs?url";
import { useEffect, useRef, useState } from "react";
import classes from "./FileView.module.css";

GlobalWorkerOptions.workerSrc = workerUrl;

/** No page is drawn larger than this, however wide the window. */
const MAX_SCALE = 1.5;

interface Size {
  width: number;
  height: number;
}

/** A PDF's pages, as wide as there is room for, drawn as they come into view. */
export default function PdfView({ data, label }: { data: ArrayBuffer; label: string }) {
  const [pdf, setPdf] = useState<{ doc: PDFDocumentProxy; sizes: Size[] } | null>(null);
  const [failed, setFailed] = useState(false);
  const column = useRef<HTMLDivElement>(null);
  const [room, setRoom] = useState(0);

  useEffect(() => {
    let gone = false;
    // pdf.js takes the bytes over; the cached ones stay as they are. It
    // fetches nothing else: fonts the file lacks come from the system.
    const task = getDocument({
      data: new Uint8Array(data.slice(0)),
      useWasm: false,
      useWorkerFetch: false,
    });
    task.promise
      .then(async (doc) => {
        const sizes: Size[] = [];
        for (let n = 1; n <= doc.numPages; n++) {
          const viewport = (await doc.getPage(n)).getViewport({ scale: 1 });
          sizes.push({ width: viewport.width, height: viewport.height });
        }
        if (!gone) setPdf({ doc, sizes });
      })
      .catch(() => {
        if (!gone) setFailed(true);
      });
    return () => {
      gone = true;
      void task.destroy();
    };
  }, [data]);

  useEffect(() => {
    const el = column.current;
    if (el === null) return;
    const observer = new ResizeObserver(([entry]) => {
      if (entry !== undefined) setRoom(entry.contentRect.width);
    });
    observer.observe(el);
    return () => {
      observer.disconnect();
    };
  }, []);

  if (failed) {
    return (
      <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />} maw="40rem" mx="md">
        This PDF cannot be shown. It may be damaged; download it to open it elsewhere.
      </Alert>
    );
  }

  return (
    <div ref={column} className={classes.pages} role="document" aria-label={label} aria-busy={pdf === null}>
      {pdf === null && (
        <Center py="xl">
          <Loader size="sm" aria-label="Loading PDF" />
        </Center>
      )}
      {pdf?.sizes.map((size, i) => {
        const scale = room > 0 ? Math.min(MAX_SCALE, room / size.width) : 1;
        return (
          <PdfPage
            key={i}
            doc={pdf.doc}
            number={i + 1}
            scale={scale}
            width={size.width * scale}
            height={size.height * scale}
          />
        );
      })}
    </div>
  );
}

function PdfPage({
  doc,
  number,
  scale,
  width,
  height,
}: {
  doc: PDFDocumentProxy;
  number: number;
  scale: number;
  width: number;
  height: number;
}) {
  const sheet = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const [seen, setSeen] = useState(false);

  // Drawn once near the view, not all at once.
  useEffect(() => {
    const el = sheet.current;
    if (el === null) return;
    const observer = new IntersectionObserver(
      ([entry]) => {
        if (entry?.isIntersecting === true) {
          setSeen(true);
          observer.disconnect();
        }
      },
      { rootMargin: "100% 0px" },
    );
    observer.observe(el);
    return () => {
      observer.disconnect();
    };
  }, []);

  useEffect(() => {
    const el = canvas.current;
    if (!seen || el === null) return;
    let gone = false;
    let task: RenderTask | null = null;
    void doc.getPage(number).then((page) => {
      if (gone) return;
      // Sharp on high-density screens.
      const viewport = page.getViewport({ scale: scale * (window.devicePixelRatio || 1) });
      el.width = Math.floor(viewport.width);
      el.height = Math.floor(viewport.height);
      task = page.render({ canvas: el, viewport });
      // A drawing cancelled for a newer one is no failure.
      task.promise.catch(() => undefined);
    });
    return () => {
      gone = true;
      task?.cancel();
    };
  }, [doc, number, scale, seen]);

  return (
    <div ref={sheet} className={classes.sheet} style={{ width, height }} aria-label={`Page ${String(number)}`}>
      <canvas ref={canvas} aria-hidden />
    </div>
  );
}
