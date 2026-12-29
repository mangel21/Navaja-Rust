(() => {
  "use strict";

  const invoke = window.__TAURI__?.core?.invoke;
  const listen = window.__TAURI__?.event?.listen;

  // Inglés por texto en español. Lo que falte aquí se queda en español.
  const I18N_EN = {
    "{n} elemento cortado · Ctrl+V en la carpeta de destino": "{n} item cut · Ctrl+V in the destination folder",
    "{n} elementos cortados · Ctrl+V en la carpeta de destino": "{n} items cut · Ctrl+V in the destination folder",
    "No hay nada cortado. Usa Ctrl+X sobre los archivos que quieras mover.": "Nothing has been cut. Press Ctrl+X on the files you want to move.",
    "Una carpeta no se puede mover dentro de sí misma.": "A folder cannot be moved into itself.",
    "Ya están en esta carpeta.": "They are already in this folder.",
    "{n} elemento movido · Ctrl+Z para deshacer": "{n} item moved · Ctrl+Z to undo",
    "{n} elementos movidos · Ctrl+Z para deshacer": "{n} items moved · Ctrl+Z to undo",
    "{n} con otro nombre porque ya existía": "{n} renamed because it already existed",
    "{n} con otro nombre porque ya existían": "{n} renamed because they already existed",
    "Movidos {done} de {total}. El resto sigue cortado. {error}": "Moved {done} of {total}. The rest is still cut. {error}",
    "Recordar siempre el orden de esta carpeta": "Always remember this folder's order",
    "Vista propia: esta carpeta recuerda su último orden. Clic para usar la general": "Own view: this folder remembers its last order. Click to use the general one",
    "«{name}» recordará siempre su última vista": "“{name}” will always remember its last view",
    "«{name}» vuelve a usar la vista general": "“{name}” is back to the general view",
    "No se pudo guardar la vista.": "Could not save the view.",
    "Ruta copiada": "Path copied",
    "{n} rutas copiadas": "{n} paths copied",
    "No se pudo copiar la ruta.": "Could not copy the path.",
    "Cortar (Ctrl+X)": "Cut (Ctrl+X)",
    "Mover aquí (Ctrl+V)": "Move here (Ctrl+V)",
    "Copiar ruta (Ctrl+Mayús+C)": "Copy path (Ctrl+Shift+C)",
    "Cortar / mover aquí": "Cut / move here",
    "Ctrl+Mayús+C": "Ctrl+Shift+C",
    "Copiar ruta": "Copy path",
    "Ctrl+Intro": "Ctrl+Enter",
    "Carpeta en otra pestaña": "Folder in another tab",
    "Convertir o aplicar al PDF": "Convert or apply to PDF",
    "Doble clic": "Double-click",
    "Abrir el resultado en Convertir": "Open the result in Convert",
    "Parar": "Stop",
    "Parando…": "Stopping…",
    "Termina el archivo en curso y deja el resto pendiente": "Finishes the current file and leaves the rest pending",
    "Parado. El resto sigue pendiente.": "Stopped. The rest is still pending.",
    "En espera": "Waiting",
    "Reintentar {n}": "Retry {n}",
    "No se convierte en este modo": "Not converted in this mode",
    "No se pudieron añadir {n} PDF. {error}": "{n} PDFs could not be added. {error}",

    "Navegación principal": "Main navigation",
    "Contraer o expandir barra": "Collapse or expand sidebar",
    "Archivos (Ctrl+1)": "Files (Ctrl+1)",
    "Convertir (Ctrl+2)": "Convert (Ctrl+2)",
    "Sistema (Ctrl+4)": "System (Ctrl+4)",
    "Archivos": "Files",
    "Convertir": "Convert",
    "Sistema": "System",
    "Cambiar tema": "Change theme",
    "Negro": "Black",
    "Grafito": "Graphite",
    "Claro": "Light",
    "Crema": "Cream",
    "Rust nativo": "Native Rust",
    "{n} hilos CPU": "{n} CPU threads",

    "Barra superior": "Top bar",
    "Mostrar en la carpeta": "Show in folder",
    "Mostrar en la carpeta dentro de Archivos": "Show the file in its folder in Files",
    "Volver a Navaja": "Back to Navaja",
    "Volver a la ventana principal de Navaja": "Back to the main Navaja window",
    "Segundo visor": "Second viewer",
    "Fijar": "Pin",
    "Fijada": "Pinned",
    "Fijar ventana siempre delante (P)": "Keep window on top (P)",
    "Ventana fijada delante": "Window pinned on top",
    "Ventana fijada siempre delante": "Window pinned on top",
    "Ventana desenfijada": "Window unpinned",
    "Pantalla completa (F11)": "Full screen (F11)",
    "Bandeja": "Tray",
    "Ocultar en bandeja al cerrar": "Hide to tray on close",
    "Bandeja desactivada": "Tray off",
    "Atajos de teclado (F1)": "Keyboard shortcuts (F1)",
    "Directo · {codec}": "Direct · {codec}",
    "Transcodificado": "Transcoded",
    "VISOR": "VIEWER",

    "Arrastra la forma de onda para desplazarte": "Drag the waveform to seek",
    "Aleatorio (S)": "Shuffle (S)",
    "Anterior (←)": "Previous (←)",
    "Siguiente (→)": "Next (→)",
    "Reproducir / Pausar (Espacio)": "Play / Pause (Space)",
    "Repetir (R)": "Repeat (R)",
    "Velocidad de reproducción": "Playback speed",
    "Velocidad": "Speed",
    "Velocidad {n}×": "Speed {n}×",
    "Silenciar (M)": "Mute (M)",
    "Volumen": "Volume",
    "Cola": "Queue",
    "Cola de audio": "Audio queue",
    "Cola de vídeo": "Video queue",
    "Cola de la carpeta": "Folder queue",
    "Cola de la carpeta (L)": "Folder queue (L)",
    "Cola de carpeta (L)": "Folder queue (L)",
    "Cerrar cola (L)": "Close queue (L)",
    "Aleatorio activado": "Shuffle on",
    "Aleatorio desactivado": "Shuffle off",
    "Repetir pista": "Repeat track",
    "Repetir carpeta": "Repeat folder",
    "Sin repetición": "Repeat off",
    "Silenciado": "Muted",
    "Audio activo": "Sound on",
    "Sonido activo": "Sound on",
    "Onda estimada (>25 MB)": "Estimated waveform (>25 MB)",
    "Estéreo": "Stereo",
    "Repetir": "Repeat",
    "Repetir vídeo activado": "Video repeat on",
    "Repetir vídeo desactivado": "Video repeat off",
    "Fotograma anterior (,)": "Previous frame (,)",
    "Fotograma siguiente (.)": "Next frame (.)",
    "{d} fotograma · {time}": "{d} frame · {time}",
    "2× temporal": "2× while held",

    "ONEDRIVE · SOLO NUBE": "ONEDRIVE · CLOUD ONLY",
    "Primer elemento": "First item",
    "Último elemento": "Last item",
    "Carpeta sin más archivos de este tipo": "No more files of this type in the folder",
    "«{name}» enviado a la Papelera": "“{name}” sent to the Recycle Bin",
    "Alejar (-)": "Zoom out (-)",
    "Acercar (+)": "Zoom in (+)",
    "Ajustar": "Fit",
    "Ajustar (0)": "Fit (0)",
    "Tamaño real 100% (1)": "Actual size 100% (1)",
    "Rotar": "Rotate",
    "Rotar 90° (R)": "Rotate 90° (R)",
    "Rotación {n}°": "Rotation {n}°",
    "Voltear": "Flip",
    "Espejo horizontal": "Mirror horizontally",
    "Espejo activado": "Mirror on",
    "Espejo desactivado": "Mirror off",
    "Recortar": "Crop",
    "Recortar (Enter aplica, Esc cancela)": "Crop (Enter applies, Esc cancels)",
    "Quitar el recorte (Esc)": "Remove the crop (Esc)",
    "Aplicar el recorte (Enter)": "Apply the crop (Enter)",
    "Guardar copia": "Save copy",
    "Guardar una copia con el giro, el espejo y el recorte": "Save a copy with the rotation, mirror and crop",
    "Copia guardada: {path}": "Copy saved: {path}",
    "No se pudo guardar la copia.": "The copy could not be saved.",
    "Cuentagotas (C)": "Eyedropper (C)",
    "Cuentagotas activo · clic para copiar #RRGGBB": "Eyedropper on · click to copy #RRGGBB",
    "{hex} · ({x}, {y}) copiado": "{hex} · ({x}, {y}) copied",
    "Color {hex} copiado al portapapeles": "Color {hex} copied to the clipboard",
    "Foco": "Focus",
    "Modo foco (F)": "Focus mode (F)",
    "Papelera": "Recycle Bin",
    "Enviar a Papelera (Supr)": "Send to Recycle Bin (Del)",

    "Buscar texto en el PDF (Enter)...": "Find text in the PDF (Enter)...",
    "Coincidencia anterior": "Previous match",
    "Siguiente coincidencia": "Next match",
    "Cerrar búsqueda (Esc)": "Close search (Esc)",
    "Miniaturas": "Thumbnails",
    "Miniaturas de páginas": "Page thumbnails",
    "Ocultar miniaturas": "Hide thumbnails",
    "Miniaturas a la derecha": "Thumbnails on the right",
    "Página anterior (← / RePág)": "Previous page (← / PgUp)",
    "Página siguiente (→ / AvPág)": "Next page (→ / PgDn)",
    "Ir a página": "Go to page",
    "Ir a página {n}": "Go to page {n}",
    "Página {n}": "Page {n}",
    "Papel": "Paper",
    "Oscuro": "Dark",
    "Alternar papel claro / oscuro invertido (T)": "Toggle light / inverted dark paper (T)",
    "Buscar": "Find",
    "Buscar en el PDF (Ctrl+F)": "Find in the PDF (Ctrl+F)",
    "Exportar PNG": "Export PNG",
    "Exportar página actual como PNG": "Export the current page as PNG",
    "Editar páginas…": "Edit pages…",
    "Editar páginas en la vista PDF": "Edit pages in the PDF view",
    "Pág. {page} · {n} coinc.": "Page {page} · {n} matches",
    "Sin coincidencias en el PDF": "No matches in the PDF",
    "PDF: oscuro invertido": "PDF: inverted dark",
    "PDF: papel claro": "PDF: light paper",
    "PDF: ajustar": "PDF: fit",
    "PNG guardado: {name}": "PNG saved: {name}",
    "Copiar texto": "Copy text",
    "Copiar el texto de esta página": "Copy the text of this page",
    "Texto copiado: {n} caracteres": "Text copied: {n} characters",
    "Esta página no contiene texto seleccionable.": "This page has no selectable text.",
    "No se pudo copiar el texto.": "The text could not be copied.",
    "Firmar": "Sign",
    "Firmar PDF": "Sign PDF",
    "Dibujar una firma y colocarla en esta página": "Draw a signature and place it on this page",
    "Dibuja aquí tu firma": "Draw your signature here",
    "Azul": "Blue",
    "Rojo": "Red",
    "Fino": "Fine",
    "Medio": "Medium",
    "Cargar PNG": "Load PNG",
    "Quitar fondo blanco": "Remove white background",
    "La firma queda dibujada en la página. No es un certificado digital.": "The signature is drawn on the page. It is not a digital certificate.",
    "Colocar en página": "Place on page",
    "Arrastra para mover la firma": "Drag to move the signature",
    "Arrastra para cambiar el tamaño": "Drag to resize",
    "Guardar PDF firmado": "Save signed PDF",
    "No se pudo leer esa imagen.": "That image could not be read.",
    "PDF firmado: {path}": "Signed PDF: {path}",

    "Lugares y unidades": "Places and drives",
    "Lugares": "Places",
    "Unidades": "Drives",
    "Escritorio": "Desktop",
    "Descargas": "Downloads",
    "Documentos": "Documents",
    "Imágenes": "Pictures",
    "Vídeos": "Videos",
    "Música": "Music",
    "Inicio": "Home",
    "{free} libres de {total}": "{free} free of {total}",
    "Nueva pestaña (Ctrl+T)": "New tab (Ctrl+T)",
    "Cerrar pestaña (Ctrl+W)": "Close tab (Ctrl+W)",
    "{n} elementos": "{n} items",
    "{n} coincidencias": "{n} matches",
    "Atrás (Alt+Izq)": "Back (Alt+Left)",
    "Adelante (Alt+Der)": "Forward (Alt+Right)",
    "Subir nivel (Alt+Arriba)": "Up one level (Alt+Up)",
    "Actualizar (F5)": "Refresh (F5)",
    "Clic para editar la ruta (Ctrl+L)": "Click to edit the path (Ctrl+L)",
    "Alternar filtro local (Ctrl+F) / búsqueda paralela (Ctrl+Shift+F)": "Toggle local filter (Ctrl+F) / parallel search (Ctrl+Shift+F)",
    "No se pudo abrir el archivo.": "Could not open the file.",
    "Filtrar": "Filter",
    "Pega rutas": "Paste paths",
    "Ruta PDF": "PDF path",
    "Lote": "Batch",
    "Filtrar carpeta (Ctrl+F)": "Filter folder (Ctrl+F)",
    "Buscar recursivo (*patron*)": "Search subfolders (*pattern*)",
    "Buscar recursivo (*patron*) + Enter": "Search subfolders (*pattern*) + Enter",
    "Limpiar": "Clear",
    "Nueva carpeta": "New folder",
    "Renombrar (F2)": "Rename (F2)",
    "Renombrar en lote ({n} elementos, F2)": "Batch rename ({n} items, F2)",
    "Enviar a la Papelera (Supr)": "Send to Recycle Bin (Del)",
    "Vista rápida (Espacio)": "Quick look (Space)",
    "Vista rápida": "Quick look",
    "Nombre": "Name",
    "Carpeta": "Folder",
    "Tipo": "Type",
    "Tamaño": "Size",
    "Modificado": "Modified",
    "CARPETA": "FOLDER",
    "ARCHIVO": "FILE",
    "archivo": "file",
    "carpeta": "folder",
    "Hoy": "Today",
    "Ayer": "Yesterday",
    "Esta semana": "This week",
    "Este mes": "This month",
    "Anterior": "Older",
    "Carpetas": "Folders",
    "Esta carpeta está vacía.": "This folder is empty.",
    "Sin coincidencias en subcarpetas.": "No matches in subfolders.",
    "Ningún archivo coincide con el filtro.": "No file matches the filter.",
    "Sin selección": "Nothing selected",
    "1 seleccionado · {what}": "1 selected · {what}",
    "{n} seleccionados · {what}": "{n} selected · {what}",
    "Carpetas primero": "Folders first",
    "Mostrar carpetas antes que archivos": "Show folders before files",
    "Iconos en color": "Color icons",
    "Tintes sutiles por familia solo en los iconos": "Subtle tints by file type, icons only",
    "Comprimir ZIP": "Compress to ZIP",
    "Extraer ZIP": "Extract ZIP",
    "Enviar a Convertir": "Send to Convert",
    "Enviar a PDF": "Send to PDF",
    "A Convertir": "To Convert",
    "A Convertir ({n})": "To Convert ({n})",
    "A PDF": "To PDF",
    "A PDF ({n})": "To PDF ({n})",
    "Selecciona un archivo o pulsa": "Select a file or press",
    "para previsualizar imágenes, texto, PDF o vídeo al instante.": "to preview images, text, PDF or video instantly.",
    "Abrir": "Open",
    "Explorador": "Explorer",
    "Copiar": "Copy",
    "Extensión": "Extension",
    "Dimensiones": "Dimensions",
    "Canal alfa": "Alpha channel",
    "Sí": "Yes",
    "{n} página": "{n} page",
    "{n} páginas": "{n} pages",
    "Páginas": "Pages",
    "Autor": "Author",
    "Productor": "Producer",
    "Protección": "Protection",
    "Cifrado": "Encrypted",
    "Resolución": "Resolution",
    "Duración": "Duration",
    "Códec": "Codec",
    "Rango": "Range",
    "Tabla": "Table",
    "{rows} filas × {cols} col.": "{rows} rows × {cols} col.",
    "Columnas": "Columns",
    "Aviso": "Notice",
    "[… truncado a 16 KB]": "[… truncated to 16 KB]",
    "Mostrar en el Explorador": "Show in Explorer",
    "Comprimir a ZIP": "Compress to ZIP",
    "Extraer ZIP aquí": "Extract ZIP here",
    "Copiar archivo (Ctrl+C)": "Copy file (Ctrl+C)",
    "Duplicar (Ctrl+D)": "Duplicate (Ctrl+D)",
    "SHA-256 en {time}": "SHA-256 in {time}",
    "Renombrar elemento": "Rename item",
    "Renombrado a «{name}» · Ctrl+Z para deshacer": "Renamed to “{name}” · Ctrl+Z to undo",
    "Renombrar en lote": "Batch rename",
    "Renombrar en lote ({n} elementos)": "Batch rename ({n} items)",
    "Plantilla de nombre": "Name template",
    "Actual": "Current",
    "Nuevo": "New",
    "Aplicar": "Apply",
    "Cancelar": "Cancel",
    "Aceptar": "OK",
    " ({n} solo-nube omitidos)": " ({n} cloud-only skipped)",
    "{n} copia creada{skip}": "{n} copy created{skip}",
    "{n} copias creadas{skip}": "{n} copies created{skip}",
    "No hay pestañas cerradas para reabrir.": "No closed tabs to reopen.",
    "Carpeta «{name}» creada": "Folder “{name}” created",
    "{n} elemento enviado a la Papelera": "{n} item sent to the Recycle Bin",
    "{n} elementos enviados a la Papelera": "{n} items sent to the Recycle Bin",
    "{n} archivo copiado": "{n} file copied",
    "{n} archivos copiados": "{n} files copied",
    "ZIP creado ({n} archivo, {size}){skip}": "ZIP created ({n} file, {size}){skip}",
    "ZIP creado ({n} archivos, {size}){skip}": "ZIP created ({n} files, {size}){skip}",
    "Extraído {n} archivo en «{dir}»": "{n} file extracted to “{dir}”",
    "Extraídos {n} archivos en «{dir}»": "{n} files extracted to “{dir}”",

    "Ir a carpeta": "Go to folder",
    "Ir a carpeta, lugar, unidad o ruta (.., ~)...": "Go to folder, place, drive or path (.., ~)...",
    "↑/↓ elegir · Enter abrir · Ctrl+Enter pestaña nueva": "↑/↓ choose · Enter open · Ctrl+Enter new tab",
    "Sin carpetas coincidentes. Escribe una ruta absoluta, «..» o «~».": "No matching folders. Type an absolute path, “..” or “~”.",
    "Carpeta superior (..)": "Parent folder (..)",
    "Ir a «{path}»": "Go to “{path}”",
    "Ruta": "Path",
    "Subir": "Up",
    "Lugar": "Place",
    "Unidad": "Drive",
    "Reciente": "Recent",

    "Añadir": "Add",
    "Añadir ruta de archivo o arrastra aquí...": "Add a file path or drop files here...",
    "Copiar resultados": "Copy results",
    "SOLTAR AQUÍ": "DROP HERE",
    "Imágenes, vídeos, audio, datos, documentos o ZIP para añadir al lote": "Images, videos, audio, data, documents or ZIP to add to the batch",
    "Imagen": "Image",
    "Vídeo": "Video",
    "Datos": "Data",
    "Formato de salida": "Output format",
    "Calidad JPEG": "JPEG quality",
    "Lado máx. (px)": "Max side (px)",
    "Misma carpeta que cada entrada": "Same folder as each input",
    "Límite por destino": "Limit by destination",
    "Ej. 10 o 8,5": "E.g. 10 or 8.5",
    "Formato": "Format",
    "Aceleración por GPU": "GPU acceleration",
    "Conservar 60 fps originales": "Keep original 60 fps",
    "Crear ZIP": "Create ZIP",
    "Encoger vídeo": "Shrink video",
    "Convertir audio": "Convert audio",
    "Convertir datos": "Convert data",
    "Convertir documentos": "Convert documents",
    "EXTRAER": "EXTRACT",
    "Esos archivos ya están en el lote.": "Those files are already in the batch.",
    "Ver": "Show",
    "Quitar": "Remove",
    "Encogiendo vídeo": "Shrinking video",
    "Convirtiendo audio": "Converting audio",
    "Convirtiendo datos": "Converting data",
    "Convirtiendo documentos": "Converting documents",
    "Extrayendo ZIP": "Extracting ZIP",
    "Creando ZIP": "Creating ZIP",
    "Error al convertir": "Conversion failed",
    "Error al encoger": "Shrinking failed",
    "{ok}/{total} · Copiado": "{ok}/{total} · Copied",
    "{ok}/{total} extraídos": "{ok}/{total} extracted",
    "Lote completado en {time}": "Batch done in {time}",
    "Lote terminado con avisos": "Batch finished with warnings",
    "Vídeo listo y copiado al portapapeles ({time})": "Video ready and copied to the clipboard ({time})",
    "{n} resultado copiado": "{n} result copied",
    "{n} resultados copiados": "{n} results copied",
    "Archivo copiado.": "File copied.",

    "0 pág.": "0 pages",
    "{n} pág.": "{n} pages",
    "{n} PÁG.": "{n} PAGES",
    "Añadir ruta de archivo .pdf o arrastra aquí...": "Add a .pdf file path or drop files here...",
    "Operación": "Operation",
    "Unir": "Merge",
    "Extraer": "Extract",
    "Operación PDF": "PDF operation",
    "Páginas a extraer": "Pages to extract",
    "Ej. 1-3, 5, 8- o impares": "E.g. 1-3, 5, 8- or impares (odd)",
    "Ángulo de giro": "Rotation angle",
    "Páginas a rotar": "Pages to rotate",
    "todas, 1-3, impares...": "todas (all), 1-3, impares (odd)...",
    "Unir PDFs": "Merge PDFs",
    "Extraer páginas": "Extract pages",
    "Rotar {n}°": "Rotate {n}°",
    "UNIDO": "MERGED",
    "EXTRAÍDO": "EXTRACTED",
    "ROTADO {n}°": "ROTATED {n}°",
    "Selecciona archivos con extensión .pdf.": "Select files with the .pdf extension.",
    "PDF copiado al portapapeles.": "PDF copied to the clipboard.",
    "Bajar": "Down",

    "Actualizar": "Refresh",
    "Apariencia": "Appearance",
    "Integración con Windows": "Windows integration",
    "Menú contextual del Explorador": "Explorer context menu",
    "Acceso directo en el Escritorio": "Desktop shortcut",
    "Inicio rápido en la bandeja": "Quick start in the tray",
    "No disponible en esta compilación.": "Not available in this build.",
    "Integración con Windows aplicada": "Windows integration applied",
    "Compilador": "Compiler",
    "Hilos lógicos": "Logical threads",
    "Plataforma": "Platform",
    "Carpeta base": "Base folder",
    "No disponible": "Not available",
    "Atajos de teclado": "Keyboard shortcuts",

    "Cerrar (Esc)": "Close (Esc)",
    "Cancelar (Esc)": "Cancel (Esc)",
    "Ctrl+Mayús+T": "Ctrl+Shift+T",
    "Ctrl+Mayús+F": "Ctrl+Shift+F",
    "Espacio": "Space",
    "Supr": "Del",
    "RePág": "PgUp",
    "AvPág": "PgDn",
    "Paleta «Ir a carpeta»": "“Go to folder” palette",
    "Nueva / cerrar pestaña": "New / close tab",
    "Reabrir pestaña cerrada": "Reopen closed tab",
    "Editar barra de ruta": "Edit the path bar",
    "Filtro local / búsqueda paralela": "Local filter / parallel search",
    "Alternar Vista rápida": "Toggle Quick look",
    "Renombrar (1) o en lote (>1)": "Rename (1) or batch (>1)",
    "Duplicar selección": "Duplicate selection",
    "Deshacer renombrado / carpeta": "Undo rename / folder",
    "Copiar / seleccionar todo": "Copy / select all",
    "Papelera / actualizar": "Recycle Bin / refresh",
    "Atrás / adelante / subir": "Back / forward / up",
    "Visores (Foto · Vídeo · Audio)": "Viewers (Photo · Video · Audio)",
    "Archivo anterior / siguiente": "Previous / next file",
    "Fijar ventana siempre delante": "Keep window on top",
    "Modo foco / pantalla completa": "Focus mode / full screen",
    "Zoom foto (rueda hacia cursor)": "Photo zoom (wheel towards cursor)",
    "Rotar o repetir / cuentagotas": "Rotate or repeat / eyedropper",
    "Reproducir / pausar": "Play / pause",
    "Fotograma anterior / siguiente": "Previous / next frame",
    "Velocidad / silenciar": "Speed / mute",
    "Cola de carpeta / Papelera": "Folder queue / Recycle Bin",
    "PDF y Convertir": "PDF and Convert",
    "Página anterior / siguiente PDF": "Previous / next PDF page",
    "Papel oscuro / buscar texto PDF": "Dark paper / find PDF text",
    "Archivos · Convertir · PDF · Sistema": "Files · Convert · PDF · System",
    "Mostrar u ocultar esta hoja": "Show or hide this sheet",

    "Editar": "Edit",
    "Voltear y recortar": "Flip and crop",
    "Más acciones": "More actions",
    "Solo nube": "Cloud only",
    "«{name}» está solo en OneDrive. Navaja no lo descarga para enseñarlo.": "“{name}” is only in OneDrive. Navaja does not download it to show it.",
    "Bandeja activa: al cerrar, Navaja sigue en la bandeja": "Tray on: Navaja stays in the tray when you close it",
    "{n} elemento renombrado · Ctrl+Z para deshacer": "{n} item renamed · Ctrl+Z to undo",
    "{n} elementos renombrados · Ctrl+Z para deshacer": "{n} items renamed · Ctrl+Z to undo",
    "Nombre original": "Original name",
    "Número con 2 cifras": "2-digit number",
    "Número con 3 cifras": "3-digit number",
    "Nombre de la carpeta": "Folder name",
    "Suelta archivos aquí": "Drop files here",
    "O añade una ruta arriba, o envíalos desde Archivos. El modo se elige solo según el tipo.": "Or add a path above, or send them from Files. The mode is picked from the file type.",
    "Cualquier archivo o carpeta": "Any file or folder",
    "Modo de conversión": "Conversion mode",
    "Carpeta de salida": "Output folder",
    "Sobrescribir si ya existe": "Overwrite if it exists",
    "Color de fondo": "Background color",
    "Sustituye a las zonas transparentes": "Replaces transparent areas",
    "Falta FFmpeg": "FFmpeg is missing",
    "Vídeo y audio lo necesitan; el resto funciona sin él.": "Video and audio need it; everything else works without it.",
    "Otro tamaño (MB)": "Other size (MB)",
    "Copiar al portapapeles al terminar": "Copy to clipboard when done",
    "WAV y FLAC no pierden calidad: no usan bitrate.": "WAV and FLAC are lossless: they do not use a bitrate.",
    "De un vídeo se extrae su pista de audio.": "For a video, its audio track is extracted.",
    "Se omiten los archivos que están solo en la nube.": "Cloud-only files are skipped.",
    "Destino": "Destination",
    "Automático, junto al original": "Automatic, next to the original",
    "Convertir imágenes": "Convert images",
    "Abrir carpeta": "Open folder",
    "Copia los archivos para pegarlos donde quieras": "Copies the files so you can paste them anywhere",
    "Convirtiendo imágenes": "Converting images",
    "{ok}/{total} listos": "{ok}/{total} done",
    "{n} % menos": "{n}% smaller",
    "{n} % más": "{n}% larger",
    "En {name}": "In {name}",
    "{n} archivo → ZIP": "{n} file → ZIP",
    "{n} archivos → ZIP": "{n} files → ZIP",
    "ZIP creado ({size}) en {time}": "ZIP created ({size}) in {time}",
    "{n} archivo extraído": "{n} file extracted",
    "{n} archivos extraídos": "{n} files extracted",
    "WhatsApp ligero": "WhatsApp light",
    "Correo": "Email",
    "Suelta documentos PDF aquí": "Drop PDF documents here",
    "O añade una ruta arriba, o envíalos desde Archivos.": "Or add a path above, or send them from Files.",
    "Añade dos o más. Se unen en el orden de la lista.": "Add two or more. They are merged in list order.",
    "Ej. 1-3, 5, 8-, impares, pares o todas. Se aplica al documento seleccionado.": "E.g. 1-3, 5, 8-, impares (odd), pares (even) or todas (all). Applies to the selected document.",
    "Ruta de salida": "Output path",
    "Automática, junto al original": "Automatic, next to the original",
    "PDF listo en {time}": "PDF ready in {time}",
    "Atajos (F1)": "Shortcuts (F1)",
    "«Abrir con Navaja» al hacer clic derecho en un archivo.": "“Open with Navaja” when you right-click a file.",
    "Un icono para abrir Navaja.": "An icon to open Navaja.",
    "Se prepara al iniciar sesión para abrirse al instante.": "Gets ready at sign-in so it opens instantly.",
    "Cambios sin aplicar": "Changes not applied",
    "Entorno": "Environment",
    "Motores": "Engines",
    "Formatos de salida": "Output formats",
    "Límites de vídeo": "Video limits",
    "Instalado": "Installed",
    "No instalado (solo vídeo y audio)": "Not installed (video and audio only)",
  };

  const ROW_H = 30;
  const OVERSCAN = 10;

  let nextTabId = 1;
  // Vistas del explorador: una general y la propia de cada carpeta con el candado cerrado.
  const VIEWS_KEY = "navaja_views";
  const SORT_KEYS = ["nombre", "tipo", "tamano", "fecha"];

  function readViews() {
    const clean = (v) => (v && SORT_KEYS.includes(v.sort)
      ? { sort: v.sort, sortDir: v.sortDir === -1 ? -1 : 1, dirsFirst: v.dirsFirst !== false }
      : null);
    let saved = null;
    try { saved = JSON.parse(localStorage.getItem(VIEWS_KEY) || "null"); } catch (_) {}
    const locked = new Map();
    for (const [dir, view] of Object.entries(saved?.locked || {})) {
      const ok = clean(view);
      if (ok) locked.set(dir, ok);
    }
    const general = clean(saved?.general)
      || { sort: "nombre", sortDir: 1, dirsFirst: localStorage.getItem("navaja_dirs_first") !== "0" };
    return { general, locked };
  }

  function makeTab(dir = "") {
    return {
      id: nextTabId++,
      path: dir,
      parent: null,
      history: [],
      histIndex: -1,
      ...state.views.general, // sort, sortDir, dirsFirst
      entries: [],
      filtered: [],
      displayItems: [],
      filterQuery: "",
      searchMode: false,
      searchQuery: "",
      selected: new Set(),
      anchor: -1,
      focus: -1,
      scrollTop: 0,
      elapsedMs: 0,
    };
  }

  const state = {
    views: readViews(),
    view: "files",
    theme: localStorage.getItem("navaja_theme") || "negro",
    lang: localStorage.getItem("navaja_lang") === "en" ? "en" : "es",
    collapsed: localStorage.getItem("navaja_rail_collapsed") === "1",
    quickLookOpen: true,
    quickLookReqId: 0,
    colorIcons: localStorage.getItem("navaja_color_icons") === "1",
    shellIconBaseUrl: null,
    alwaysOnTop: false,
    quickPlaces: [],
    drives: [],
    recentDirs: (() => {
      try { return JSON.parse(localStorage.getItem("navaja_recent_dirs") || "[]") || []; }
      catch (_) { return []; }
    })(),
    closedTabs: [],
    gotoOpen: false,
    gotoItems: [],
    gotoIdx: 0,
    batchRenamePaths: [],
    batchRenamePlan: null,
    batchRenameTimer: null,
    shortcutsOpen: false,
    rubberBand: null,
    dragOutPending: null,
    suppressNextRowClick: false,
    system: null,
    winStatus: undefined, // sin consultar; null = el backend no responde
    boot: null,
    capabilitiesLoaded: false,
    placesLoaded: false,
    trayMode: false,
    muted: false,
    viewerOnly: new URLSearchParams(location.search).get("viewer") === "1",

    // Visor de foto/audio/vídeo (descriptor versionado + ffprobe solapado + vecinos)
    viewerReqId: 0,
    viewerDesc: null,
    viewerPlan: null,
    viewerFrameVerified: false,
    viewerAudioBytes: null,
    viewerError: null,
    viewerFirstMarkSent: false,
    viewerFocus: false,
    viewerQueueOpen: false,
    viewerSiblings: { kind: null, index: 0, items: [] },
    viewerPreloadCache: new Map(),
    viewerPhoto: {
      scale: 1,
      panX: 0,
      panY: 0,
      rot: 0,
      fitMode: true,
      panning: false,
      panStartX: 0,
      panStartY: 0,
      panOriginX: 0,
      panOriginY: 0,
      eyedropper: false,
      offscreen: null,
      offscreenCtx: null,
      offscreenSrc: null,
      lastColor: null,
      hoverPixel: null,
      flipH: false,
      editing: false, // barra «Editar» abierta; se conserva al pasar de foto
      savedEdit: "",
      // Recorte en píxeles de la imagen original (tras EXIF, antes de espejo y giro)
      crop: null,
      cropping: false,
      cropDraft: null,
      cropDrag: null,
      lastMouseX: null,
      lastMouseY: null,
    },
    viewerAudio: {
      speeds: [0.5, 0.75, 1, 1.25, 1.5, 2],
      speedIdx: 2,
      repeat: "off", // off | all | one
      shuffle: false,
      peaks: [],
      peaksReal: false,
      waveStatus: () => "",
      decodeAbort: null,
      decodeCtx: null,
      rafId: 0,
      dragging: false,
      dragMoved: false,
      dragStartX: 0,
      dragStartTime: 0,
    },
    viewerVideo: {
      speeds: [0.5, 0.75, 1, 1.25, 1.5, 2],
      speedIdx: 2,
      repeat: false,
      holdTimer: null,
      holding2x: false,
      preHoldRate: 1,
      scrubbing: false,
      scrubStartX: 0,
      scrubStartY: 0,
      scrubStartTime: 0,
      suppressClick: false,
    },
    viewerPdf: {
      page: 1,
      pageCount: 1,
      scale: 1.25,
      renderedScale: 0,
      fitMode: true,
      darkPaper: false,
      thumbsOpen: false,
      thumbsRenderedPath: null,
      searchOpen: false,
      searchQuery: "",
      searchHits: [],
      searchIdx: -1,
      renderTimer: null,
      baseUrl: null,
      path: null,
      baseW: 0,
      baseH: 0,
    },
    // Firma: trazos e imagen del lienzo, y su posición normalizada (0..1) en la página
    sign: {
      ink: "#111111",
      pen: 7,
      strokes: [],
      active: null,
      bitmap: null,
      image: null,
      stamp: null,
      placing: false,
      saving: false,
      rect: null,
      drag: null,
    },

    // Arrastre temprano (deduplicado antes/después del montaje)
    uiMounted: false,
    earlyDragActive: false,
    earlyDropQueue: [],

    // Archivos (tabs + virtualized list)
    tabs: [], // la primera se crea justo después
    activeTabId: 1,
    searchDebounce: null,
    dirLoading: false,
    cutPaths: new Set(), // Ctrl+X: se mueven con Ctrl+V
    moving: false,

    quickLookKey: "",
    lastClickPath: null,
    typeAhead: "",
    typeAheadAt: 0,

    // Convertir
    mode: "image",
    modePicked: null, // último modo elegido a mano
    queue: [],
    imageFormat: "jpg",
    videoPreset: "discord",
    videoFormat: "mp4",
    audioFormat: "mp3",
    audioBitrate: 192,
    dataFormat: "json",
    docFormat: "html",
    zipOp: "create",
    lastOutputs: [],
    batchTimerId: 0,
    batchResult: null,
    busy: false,
    stopBatch: false,
    savedPrefs: "",

    // PDF
    pdfList: [],      // { path, name, pages, bytes, title, author, producer, encrypted }
    pdfActiveIdx: 0,
    pdfOp: "merge",   // merge | extract | rotate
    pdfDeg: 90,
    pdfBusy: false,
    pdfLastOutput: null,
    pdfResult: null,

    // Modal
    modalResolve: null,
  };

  state.tabs.push(makeTab(""));

  const $ = (id) => document.getElementById(id);
  const activeTab = () => state.tabs.find((t) => t.id === state.activeTabId) || state.tabs[0];

  // ========= IDIOMA =========
  function t(key, vars) {
    const text = (state.lang === "en" && I18N_EN[key]) || key;
    return vars ? text.replace(/\{(\w+)\}/g, (m, k) => (k in vars ? vars[k] : m)) : text;
  }

  function tn(n, one, many, vars) {
    return t(n === 1 ? one : many, { n, ...vars });
  }

  function decimal(value) {
    return state.lang === "en" ? String(value) : String(value).replace(".", ",");
  }

  // data-i18n traduce los nodos de texto propios del elemento; las otras marcas, su atributo.
  // La clave es el texto en español del HTML, que se guarda la primera vez.
  const I18N_ATTRS = [
    ["data-i18n-title", "title"],
    ["data-i18n-placeholder", "placeholder"],
    ["data-i18n-aria", "aria-label"],
  ];
  const i18nSource = new WeakMap();
  function translateDocument() {
    document.documentElement.lang = state.lang;
    document.querySelectorAll("[data-i18n]").forEach((el) => {
      if (!i18nSource.has(el)) {
        i18nSource.set(el, [...el.childNodes]
          .filter((node) => node.nodeType === Node.TEXT_NODE && node.nodeValue.trim())
          .map((node) => ({ node, raw: node.nodeValue })));
      }
      for (const { node, raw } of i18nSource.get(el)) {
        const [, pre, body, post] = raw.match(/^(\s*)([\s\S]*?)(\s*)$/);
        node.nodeValue = pre + t(body.replace(/\s+/g, " ")) + post;
      }
    });
    for (const [mark, attr] of I18N_ATTRS) {
      document.querySelectorAll(`[${mark}]`).forEach((el) => {
        if (!el.getAttribute(mark)) el.setAttribute(mark, el.getAttribute(attr));
        el.setAttribute(attr, t(el.getAttribute(mark)));
      });
    }
  }

  function renderLangPicker() {
    document.querySelectorAll("#lang-segmented .seg").forEach((b) => {
      b.classList.toggle("active", b.dataset.lang === state.lang);
    });
  }

  function setLanguage(lang, persist = true) {
    const next = lang === "en" ? "en" : "es";
    if (persist) localStorage.setItem("navaja_lang", next);
    if (next === state.lang) return;
    state.lang = next;
    applyLanguage();
  }

  // Traduce el HTML y vuelve a pintar lo que genera app.js.
  function applyLanguage() {
    translateDocument();
    renderLangPicker();
    updateTopbar();
    renderTabs();
    renderFilterHint();
    renderViewLock();
    if (activeTab().path) {
      renderFileCount();
      renderVirtualRows();
      updateSelectionUI();
    }
    renderPlacesAndDrives();
    updateRunLabel();
    renderQueue();
    renderPdfList();
    if (state.boot) populateStaticCatalog(state.boot);
    if (state.system) renderSystemStatus(state.system);
    if (state.winStatus !== undefined) renderWindowsNote();
    updateViewerToolbar();
    renderViewerQueue();
    renderBatchResult();
    renderPdfResult();
    $("audio-wave-status").textContent = state.viewerAudio.waveStatus();
    if (state.viewerDesc?.cloud_only) renderCloudMessage();
    if (state.viewerPdf.thumbsOpen) {
      state.viewerPdf.thumbsRenderedPath = null;
      renderPdfThumbs();
    }
    renderPdfSearchResults();
  }

  let toastTimer = null;
  function showToast(message, kind = "") {
    const el = $("toast");
    el.textContent = message;
    el.className = "toast" + (kind ? ` ${kind}` : "");
    el.hidden = false;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => { el.hidden = true; }, kind === "err" ? 7000 : 3200);
  }

  function formatMs(ms) {
    if (ms == null || Number.isNaN(ms)) return "—";
    return ms < 1000 ? `${decimal(ms.toFixed(1))} ms` : `${decimal((ms / 1000).toFixed(2))} s`;
  }

  function formatBytes(bytes) {
    if (bytes == null) return "—";
    let n = bytes;
    const units = ["B", "KB", "MB", "GB", "TB"];
    let i = 0;
    while (n >= 1024 && i < units.length - 1) { n /= 1024; i++; }
    return i === 0 || n >= 100 ? `${Math.round(n)} ${units[i]}` : `${decimal(n.toFixed(1))} ${units[i]}`;
  }

  function formatDate(unixSec) {
    if (!unixSec) return "—";
    const d = new Date(unixSec * 1000);
    const pad = (x) => String(x).padStart(2, "0");
    return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
  }

  function formatClock(sec) {
    if (!Number.isFinite(sec) || sec < 0) return "00:00";
    const total = Math.floor(sec);
    const h = Math.floor(total / 3600);
    const m = Math.floor((total % 3600) / 60);
    const s = total % 60;
    const pad = (x) => String(x).padStart(2, "0");
    return h > 0 ? `${h}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`;
  }

  function clamp(v, lo, hi) {
    return Math.min(hi, Math.max(lo, v));
  }

  let viewerHudTimer = null;
  function showViewerHud(text, persist = false) {
    const hud = $("viewer-hud");
    if (!hud) return;
    hud.textContent = text;
    hud.hidden = false;
    clearTimeout(viewerHudTimer);
    if (!persist) {
      viewerHudTimer = setTimeout(() => {
        if (state.viewerPhoto.cropping) showCropSize();
        else hud.hidden = true;
      }, 1150);
    }
  }

  function hideViewerHud() {
    clearTimeout(viewerHudTimer);
    const hud = $("viewer-hud");
    if (hud) hud.hidden = true;
  }

  async function copyPlainText(text) {
    try {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        await navigator.clipboard.writeText(text);
        return true;
      }
    } catch (_) {}
    try {
      const ta = document.createElement("textarea");
      ta.value = text;
      ta.style.position = "fixed";
      ta.style.opacity = "0";
      document.body.appendChild(ta);
      ta.select();
      const ok = document.execCommand("copy");
      ta.remove();
      return ok;
    } catch (_) {
      return false;
    }
  }

  function escapeHtml(text) {
    return String(text ?? "")
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  function tabDisplayTitle(path) {
    if (!path) return t("Inicio");
    const clean = path.replace(/[\\/]+$/, "");
    if (/^[A-Za-z]:$/.test(clean)) return clean + "\\";
    const parts = clean.split(/[\\/]/);
    return parts[parts.length - 1] || path;
  }

  function isShellIconCandidate(e) {
    if (!e || e.is_dir || !state.shellIconBaseUrl) return false;
    if ((e.flags || 0) & 16) return false; // F_CLOUD: nunca hidratar OneDrive
    return ["exe", "lnk", "msi", "url", "ico"].includes((e.ext || "").toLowerCase());
  }

  function iconSvgForEntry(e) {
    if (e.is_dir) {
      return `<svg class="fx-ico k-dir" viewBox="0 0 16 16"><path d="M1.8 4h4.2l1.6 1.6H14.2v7.6H1.8z" fill="none" stroke="currentColor" stroke-width="1.4"/></svg>`;
    }
    const cls = e.kind ? `k-${e.kind}` : "";
    const fallbackSvg = `<svg class="fx-ico ${cls}" viewBox="0 0 16 16"><path d="M3.5 2h6l3 3v9h-9z" fill="none" stroke="currentColor" stroke-width="1.35"/><path d="M9.5 2v3h3" fill="none" stroke="currentColor" stroke-width="1.35"/></svg>`;
    if (isShellIconCandidate(e)) {
      const url = `${state.shellIconBaseUrl}?path=${encodeURIComponent(e.full_path)}&size=32`;
      const hiddenSvg = `<svg class="fx-ico ${cls}" viewBox="0 0 16 16" hidden><path d="M3.5 2h6l3 3v9h-9z" fill="none" stroke="currentColor" stroke-width="1.35"/><path d="M9.5 2v3h3" fill="none" stroke="currentColor" stroke-width="1.35"/></svg>`;
      return `<img class="fx-ico fx-ico-real" src="${escapeHtml(url)}" width="16" height="16" alt="" loading="lazy" decoding="async" onerror="this.hidden=true;if(this.nextElementSibling)this.nextElementSibling.hidden=false;" />${hiddenSvg}`;
    }
    return fallbackSvg;
  }

  function applyExplorerPrefs() {
    const shell = $("fx-shell");
    if (shell) shell.dataset.colorIcons = state.colorIcons ? "true" : "false";
    const ciBtn = $("fx-color-icons-btn");
    if (ciBtn) ciBtn.setAttribute("aria-pressed", state.colorIcons ? "true" : "false");
  }

  const pathKey = (path) => String(path || "").replace(/[\\/]+$/, "").toLowerCase();
  const viewOf = (tab) => ({ sort: tab.sort, sortDir: tab.sortDir, dirsFirst: tab.dirsFirst });
  const sameView = (a, b) => a.sort === b.sort && a.sortDir === b.sortDir && a.dirsFirst === b.dirsFirst;
  const viewFor = (path) => state.views.locked.get(pathKey(path)) || state.views.general;

  function saveViews() {
    try {
      localStorage.setItem(VIEWS_KEY, JSON.stringify({
        general: state.views.general,
        locked: Object.fromEntries(state.views.locked),
      }));
    } catch (_) {
      showToast(t("No se pudo guardar la vista."), "err");
    }
  }

  // La vista fijada sigue a su carpeta, y a las que lleva dentro, cuando cambia de ruta.
  // Todos los pares [antes, después] se aplican a la vez: en un lote puede haber nombres cruzados.
  function relocateViews(pairs) {
    if (!pairs.length || !state.views.locked.size) return;
    const from = pairs.map(([a, b]) => [pathKey(a), pathKey(b)]).sort((a, b) => b[0].length - a[0].length);
    const stay = new Map();
    const moved = new Map();
    for (const [dir, view] of state.views.locked) {
      const hit = from.find(([a]) => dir === a || dir.startsWith(`${a}\\`));
      if (hit) moved.set(hit[1] + dir.slice(hit[0].length), view);
      else stay.set(dir, view);
    }
    if (!moved.size) return;
    state.views.locked = new Map([...stay, ...moved]);
    saveViews();
  }

  // Con el candado cerrado el cambio es de la carpeta; abierto, pasa a ser la vista general.
  function changeView(patch) {
    const tab = activeTab();
    if (!tab.path || tab.searchMode) return;
    const view = { ...viewOf(tab), ...patch };
    const key = pathKey(tab.path);
    if (state.views.locked.has(key)) state.views.locked.set(key, view);
    else state.views.general = view;
    saveViews();
    loadTabDirectory(tab, tab.path, { pushHistory: false });
  }

  function toggleViewLock() {
    const tab = activeTab();
    if (!tab.path) return;
    const key = pathKey(tab.path);
    const name = tabDisplayTitle(tab.path);
    if (state.views.locked.delete(key)) {
      showToast(t("«{name}» vuelve a usar la vista general", { name }));
    } else {
      state.views.locked.set(key, viewOf(tab));
      showToast(t("«{name}» recordará siempre su última vista", { name }), "ok");
    }
    saveViews();
    renderViewLock();
    if (!tab.searchMode && !sameView(tab, viewFor(tab.path))) loadTabDirectory(tab, tab.path, { pushHistory: false });
  }

  function renderViewLock() {
    const tab = activeTab();
    const locked = state.views.locked.has(pathKey(tab.path));
    const btn = $("fx-lock-btn");
    btn.hidden = !tab.path;
    btn.setAttribute("aria-pressed", locked ? "true" : "false");
    btn.title = t(locked
      ? "Vista propia: esta carpeta recuerda su último orden. Clic para usar la general"
      : "Recordar siempre el orden de esta carpeta");
    btn.setAttribute("aria-label", btn.title);
    $("fx-dirs-first-btn").setAttribute("aria-pressed", tab.dirsFirst ? "true" : "false");
  }

  function toggleDirsFirst() {
    changeView({ dirsFirst: !activeTab().dirsFirst });
  }

  function toggleColorIcons() {
    state.colorIcons = !state.colorIcons;
    localStorage.setItem("navaja_color_icons", state.colorIcons ? "1" : "0");
    applyExplorerPrefs();
  }

  async function toggleAlwaysOnTop(force = null) {
    if (!invoke) return null;
    const next = force == null ? !state.alwaysOnTop : !!force;
    try {
      const metrics = await invoke("set_always_on_top", { pinned: next });
      state.alwaysOnTop = !!metrics.is_always_on_top;
      updateTopbar();
      if (state.view === "viewer") {
        showViewerHud(state.alwaysOnTop ? t("Ventana fijada delante") : t("Ventana desenfijada"));
      } else {
        showToast(state.alwaysOnTop ? t("Ventana fijada siempre delante") : t("Ventana desenfijada"));
      }
      return metrics;
    } catch (err) {
      showToast(String(err), "err");
      return null;
    }
  }

  function foldSearchText(s) {
    return String(s || "")
      .normalize("NFD")
      .replace(/[\u0300-\u036f]/g, "")
      .toLowerCase();
  }

  function recordRecentDir(path) {
    const clean = String(path || "").trim();
    if (!clean) return;
    const now = Math.floor(Date.now() / 1000);
    const list = state.recentDirs.slice();
    const hit = list.find((r) => r.path.toLowerCase() === clean.toLowerCase());
    if (hit) {
      hit.visits = (hit.visits || 0) + 1;
      hit.last_ts = now;
      hit.path = clean;
    } else {
      list.push({ path: clean, visits: 1, last_ts: now });
    }
    list.sort((a, b) => (b.last_ts || 0) - (a.last_ts || 0) || (b.visits || 0) - (a.visits || 0));
    state.recentDirs = list.slice(0, 40);
    try {
      localStorage.setItem("navaja_recent_dirs", JSON.stringify(state.recentDirs));
    } catch (_) {}
    if (invoke) {
      invoke("record_recent_dir", { path: clean })
        .then((diskList) => {
          if (Array.isArray(diskList) && diskList.length) state.recentDirs = diskList;
        })
        .catch(() => {});
    }
  }

  // ========= TEMA Y RAIL =========
  function applyTheme(name) {
    const valid = ["negro", "grafito", "claro", "crema"].includes(name) ? name : "negro";
    state.theme = valid;
    document.documentElement.setAttribute("data-theme", valid);
    localStorage.setItem("navaja_theme", valid);
    document.querySelectorAll("[data-theme-pick]").forEach((el) => {
      el.classList.toggle("active", el.dataset.themePick === valid);
    });
    if (invoke) {
      invoke("set_window_theme", { theme: valid }).catch(() => {});
    }
    if (state.view === "viewer" && state.viewerDesc?.kind === "audio") {
      requestAnimationFrame(drawAudioWaveform);
    }
  }

  function applyRailState() {
    $("shell").classList.toggle("collapsed", state.collapsed);
    localStorage.setItem("navaja_rail_collapsed", state.collapsed ? "1" : "0");
  }

  function markTiming(label) {
    if (invoke) {
      return invoke("mark_timing_event", { label }).catch(() => {});
    }
  }

  function updateTopbar() {
    const badge = $("topbar-badge");
    const showFolderBtn = $("topbar-show-folder-btn");
    const toolsBtn = $("topbar-tools-btn");
    const newViewerBtn = $("topbar-new-viewer-btn");
    const pinBtn = $("topbar-pin-btn");
    const trayBtn = $("topbar-tray-btn");
    trayBtn.setAttribute("aria-pressed", state.trayMode ? "true" : "false");
    if (pinBtn) {
      pinBtn.setAttribute("aria-pressed", state.alwaysOnTop ? "true" : "false");
      pinBtn.textContent = state.alwaysOnTop ? t("Fijada") : t("Fijar");
    }
    if (state.view === "viewer" && state.viewerDesc) {
      $("topbar-title").textContent = state.viewerDesc.name;
      if (showFolderBtn) showFolderBtn.hidden = !state.viewerDesc.path;
      toolsBtn.hidden = !state.viewerOnly;
      newViewerBtn.hidden = false;
      if (state.viewerDesc.cloud_only) {
        badge.textContent = t("Solo nube");
        badge.hidden = false;
      } else if (state.viewerDesc.kind === "pdf") {
        badge.textContent = `PDF · ${state.viewerPdf.page}/${state.viewerPdf.pageCount}`;
        badge.hidden = false;
      } else if (state.viewerPlan) {
        const label =
          state.viewerPlan.plan === "transcode_hevc" ? "HEVC → H.264" :
          state.viewerPlan.plan === "remux_audio" ? "Audio → AAC" :
          state.viewerPlan.plan === "direct" ? t("Directo · {codec}", { codec: state.viewerPlan.video_codec.toUpperCase() }) :
          t("Transcodificado");
        badge.textContent = label;
        badge.hidden = false;
      } else {
        badge.textContent = (state.viewerDesc.ext || t("VISOR")).toUpperCase();
        badge.hidden = false;
      }
    } else {
      $("topbar-title").textContent =
        state.view === "files" ? t("Archivos") :
        state.view === "convert" ? t("Convertir") :
        state.view === "pdf" ? "PDF" : t("Sistema");
      badge.hidden = true;
      if (showFolderBtn) showFolderBtn.hidden = true;
      toolsBtn.hidden = true;
      newViewerBtn.hidden = true;
    }
  }

  function setView(view) {
    state.view = view;
    if (view !== "viewer" && state.viewerOnly) {
      state.viewerOnly = false;
      $("shell").classList.remove("viewer-only");
    }
    document.querySelectorAll(".nav-item").forEach((btn) => {
      btn.classList.toggle("active", btn.dataset.view === view);
    });
    document.querySelectorAll(".view").forEach((sec) => {
      sec.classList.toggle("active", sec.id === `view-${view}`);
    });
    updateTopbar();
    if (view === "files") {
      const tab = activeTab();
      if (!tab.path && tab.entries.length === 0 && !state.dirLoading) {
        loadTabDirectory(tab, state.boot?.default_dir || "");
      } else {
        renderVirtualRows();
        refreshSilently();
      }
      if (!state.placesLoaded) loadPlacesAndDrivesDeferred();
    } else if (view === "system") {
      if (!state.capabilitiesLoaded) loadSystemStatus();
      loadWindowsIntegration();
    }
  }

  // ========= MODAL LIGERO =========
  function askInputModal(title, initialValue) {
    return new Promise((resolve) => {
      state.modalResolve = resolve;
      $("modal-title").textContent = title;
      $("modal-input").value = initialValue || "";
      $("modal-backdrop").hidden = false;
      requestAnimationFrame(() => {
        const inp = $("modal-input");
        inp.focus();
        const dot = initialValue ? initialValue.lastIndexOf(".") : -1;
        if (dot > 0) inp.setSelectionRange(0, dot);
        else inp.select();
      });
    });
  }

  function closeModal(value) {
    $("modal-backdrop").hidden = true;
    const fn = state.modalResolve;
    state.modalResolve = null;
    if (state.view === "files") $("fx-viewport").focus({ preventScroll: true });
    if (fn) fn(value);
  }

  // ========= ARCHIVOS: PESTAÑAS, VIRTUALIZACIÓN Y QUICK LOOK =========
  function renderTabs() {
    const list = $("fx-tab-list");
    list.innerHTML = state.tabs
      .map((tab) => {
        const isAct = tab.id === state.activeTabId;
        const closeBtn = state.tabs.length > 1
          ? `<button class="fx-tab-close" data-close-tab="${tab.id}" type="button" title="${t("Cerrar pestaña (Ctrl+W)")}">&times;</button>`
          : "";
        return `
          <div class="fx-tab ${isAct ? "active" : ""}" data-tab-id="${tab.id}" title="${escapeHtml(tab.path || t("Inicio"))}">
            <span class="fx-tab-title">${escapeHtml(tabDisplayTitle(tab.path))}</span>
            ${closeBtn}
          </div>`;
      })
      .join("");
  }

  function renderBreadcrumbs(path) {
    const box = $("fx-breadcrumbs");
    if (!path) {
      box.innerHTML = "";
      return;
    }
    const clean = path.replace(/[\\/]+$/, "");
    const parts = clean.split(/[\\/]/).filter(Boolean);
    const crumbs = [];
    let acc = "";
    parts.forEach((seg, idx) => {
      if (idx === 0 && /^[A-Za-z]:$/.test(seg)) {
        acc = seg + "\\";
      } else {
        acc = acc.endsWith("\\") ? acc + seg : `${acc}\\${seg}`;
      }
      const isLast = idx === parts.length - 1;
      crumbs.push(
        `<button class="fx-crumb ${isLast ? "current" : ""}" data-crumb="${escapeHtml(acc)}" type="button">${escapeHtml(idx === 0 ? seg + "\\" : seg)}</button>`
      );
      if (!isLast) crumbs.push(`<span class="fx-crumb-sep">/</span>`);
    });
    box.innerHTML = crumbs.join("");
    box.scrollLeft = box.scrollWidth; // la carpeta actual, siempre a la vista
  }

  function enterPathEdit() {
    const tab = activeTab();
    $("fx-breadcrumbs").hidden = true;
    $("fx-path-form").hidden = false;
    const inp = $("fx-path-input");
    inp.value = tab.path;
    inp.focus();
    inp.select();
  }

  function exitPathEdit() {
    $("fx-path-form").hidden = true;
    $("fx-breadcrumbs").hidden = false;
  }

  function syncSidebarHighlights(currentPath) {
    const norm = (currentPath || "").replace(/[\\/]+$/, "").toLowerCase();
    document.querySelectorAll(".fx-place-btn").forEach((b) => {
      const target = (b.dataset.goPath || "").replace(/[\\/]+$/, "").toLowerCase();
      b.classList.toggle("active", target && target === norm);
    });
  }

  function dateBucketLabel(unixSec) {
    if (!unixSec) return "Anterior";
    const now = new Date();
    const todayStart = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime() / 1000;
    const yesterdayStart = todayStart - 86400;
    const weekStart = todayStart - 6 * 86400;
    const monthStart = new Date(now.getFullYear(), now.getMonth(), 1).getTime() / 1000;
    if (unixSec >= todayStart) return "Hoy";
    if (unixSec >= yesterdayStart) return "Ayer";
    if (unixSec >= weekStart) return "Esta semana";
    if (unixSec >= monthStart) return "Este mes";
    return "Anterior";
  }

  function buildDisplayItems(tab) {
    const items = tab.filtered;
    if (tab.sort !== "fecha" || tab.searchMode || items.length === 0) {
      tab.displayItems = items.map((entry, entryIdx) => ({ isGroup: false, entry, entryIdx }));
      return;
    }
    const out = [];
    let currentHeader = null;
    for (let i = 0; i < items.length; i++) {
      const e = items[i];
      const bucket = tab.dirsFirst && e.is_dir ? "Carpetas" : dateBucketLabel(e.modified);
      if (!currentHeader || currentHeader.label !== bucket) {
        currentHeader = { isGroup: true, label: bucket, count: 0 };
        out.push(currentHeader);
      }
      currentHeader.count++;
      out.push({ isGroup: false, entry: e, entryIdx: i });
    }
    tab.displayItems = out;
  }

  function sameListing(a, b) {
    return a.length === b.length && a.every((e, i) =>
      e.full_path === b[i].full_path && e.size === b[i].size && e.modified === b[i].modified && e.is_dir === b[i].is_dir);
  }

  // Foco y ancla son índices de la lista visible: al filtrar, ordenar o recargar siguen a su archivo.
  function applyLocalFilter(tab) {
    const pathAt = (i) => tab.filtered[i]?.full_path;
    const focusPath = pathAt(tab.focus);
    const anchorPath = pathAt(tab.anchor);
    rebuildVisible(tab);
    const indexOf = (path) => (path ? tab.filtered.findIndex((e) => e.full_path === path) : -1);
    tab.focus = indexOf(focusPath);
    tab.anchor = indexOf(anchorPath);
  }

  function rebuildVisible(tab) {
    const q = foldSearchText(tab.filterQuery.trim());
    if (!q || tab.searchMode) {
      tab.filtered = tab.entries;
    } else {
      const tokens = q.split(/\s+/).filter(Boolean);
      tab.filtered = tab.entries.filter((e) => {
        const name = (e.folded ??= foldSearchText(e.name));
        return tokens.every((tk) => name.includes(tk));
      });
    }
    if (tab.sort === "tipo" && !tab.searchMode) {
      tab.filtered = tab.filtered.slice().sort((a, b) =>
        (tab.dirsFirst ? Number(b.is_dir) - Number(a.is_dir) : 0) || (a.ext || "").localeCompare(b.ext || ""));
    }
    if (tab.sortDir === -1 && !tab.searchMode) {
      if (tab.dirsFirst) {
        const dirs = tab.filtered.filter((e) => e.is_dir).reverse();
        const files = tab.filtered.filter((e) => !e.is_dir).reverse();
        tab.filtered = dirs.concat(files);
      } else {
        tab.filtered = tab.filtered.slice().reverse();
      }
    }
    buildDisplayItems(tab);
  }

  async function loadTabDirectory(tab, path, opts = {}) {
    if (!invoke) return;
    const pushHistory = opts.pushHistory !== false;
    // Solo cuenta la última carpeta pedida; también anula una búsqueda a medias
    const seq = (tab.loadSeq = (tab.loadSeq || 0) + 1);
    if (!opts.silent) tab.searchSeq = (tab.searchSeq || 0) + 1;
    state.dirLoading = true;
    try {
      let res;
      let view;
      let asked = path || state.boot?.default_dir || "";
      // La ruta pedida puede ser otra forma de escribir una carpeta con vista propia
      do {
        view = viewFor(asked);
        res = await invoke("list_directory", { path: asked, sort: view.sort, dirsFirst: view.dirsFirst });
        if (tab.loadSeq !== seq || (opts.silent && tab.searchMode)) return;
        asked = res.path;
      } while (!sameView(view, viewFor(asked)));
      const sameDir = tab.path === res.path && !tab.showsResults;
      if (opts.silent && sameDir && sameView(tab, view) && sameListing(tab.rawEntries || [], res.entries)) return;
      const keep = sameDir
        ? { selected: tab.selected, focus: tab.focus, focusPath: tab.filtered[tab.focus]?.full_path, scrollTop: tab.scrollTop }
        : null;
      const keepSearch = tab.searchMode || document.activeElement === $("fx-filter-input");
      const pendingQuery = tab.searchMode ? ($("fx-filter-input").value || tab.searchQuery) : tab.filterQuery;

      if (opts.histIndex != null) {
        tab.histIndex = opts.histIndex;
      } else if (pushHistory && tab.path && tab.path !== res.path) {
        tab.history = tab.history.slice(0, tab.histIndex + 1);
        tab.history.push(res.path);
        tab.histIndex = tab.history.length - 1;
      } else if (tab.history.length === 0) {
        tab.history = [res.path];
        tab.histIndex = 0;
      }
      Object.assign(tab, view);
      tab.path = res.path;
      tab.parent = res.parent;
      tab.entries = res.entries;
      tab.rawEntries = res.entries;
      tab.showsResults = false;
      tab.elapsedMs = res.elapsed_ms;
      if (!keep) {
        tab.selected = new Set();
        tab.anchor = -1;
        tab.focus = -1;
        tab.scrollTop = 0;
      }
      if (!keepSearch) {
        tab.searchMode = false;
        tab.searchQuery = "";
        if (!keep) tab.filterQuery = "";
      } else if (tab.searchMode) {
        tab.searchQuery = pendingQuery;
      } else {
        tab.filterQuery = pendingQuery;
      }
      applyLocalFilter(tab);
      if (!sameDir) recordRecentDir(res.path);
      if (keep) {
        const present = new Set(res.entries.map((e) => e.full_path));
        tab.selected = new Set([...keep.selected].filter((p) => present.has(p)));
        // El archivo enfocado ya no está: el foco pasa al que ocupa su sitio
        if (keep.focusPath && tab.focus < 0) tab.focus = Math.min(keep.focus, tab.filtered.length - 1);
        tab.scrollTop = keep.scrollTop;
      }
      const wanted = [].concat(opts.selectPath || []).map((p) => String(p).toLowerCase());
      if (wanted.length) {
        const want = new Set(wanted);
        const found = [];
        tab.filtered.forEach((e, i) => { if (want.has(e.full_path.toLowerCase())) found.push(i); });
        if (found.length) {
          tab.selected = new Set(found.map((i) => tab.filtered[i].full_path));
          tab.focus = tab.anchor = found[0];
        }
      }
      if (tab.id === state.activeTabId) {
        syncActiveTabUI({ preserveFilterInput: keepSearch });
        if (wanted.length && tab.focus >= 0) ensureIndexVisible(tab.focus);
        if (tab.searchMode && pendingQuery.trim()) {
          runDeepSearch(tab, pendingQuery);
        }
      } else {
        renderTabs();
      }
    } catch (err) {
      if (tab.loadSeq === seq && !opts.silent) showToast(String(err), "err");
    } finally {
      if (tab.loadSeq === seq) state.dirLoading = false;
    }
  }

  // Recarga sin molestar: conserva selección, foco y desplazamiento, y no repinta si nada ha cambiado.
  function refreshSilently() {
    const tab = activeTab();
    if (state.view !== "files" || !tab.path || tab.searchMode || state.dirLoading || state.rubberBand) return;
    loadTabDirectory(tab, tab.path, { pushHistory: false, silent: true });
  }

  function goHistory(delta) {
    const tab = activeTab();
    const next = tab.histIndex + delta;
    if (next >= 0 && next < tab.history.length) loadTabDirectory(tab, tab.history[next], { histIndex: next });
  }

  async function runDeepSearch(tab, pattern) {
    const q = pattern.trim();
    const searchRoot = tab.path || state.boot?.default_dir || "";
    if (!q) {
      loadTabDirectory(tab, searchRoot, { pushHistory: false });
      return;
    }
    const seq = (tab.searchSeq = (tab.searchSeq || 0) + 1);
    tab.searchMode = true;
    tab.searchQuery = q;
    try {
      const res = await invoke("search_directory", {
        root: searchRoot,
        pattern: q,
        limit: 1000,
      });
      if (tab.searchSeq !== seq) return;
      tab.searchMode = true;
      tab.showsResults = true;
      if (tab.id === state.activeTabId) tab.searchQuery = $("fx-filter-input").value.trim() || q;
      tab.elapsedMs = res.elapsed_ms;
      tab.entries = res.results.map((r) => ({
        name: r.name,
        full_path: r.path,
        folder: r.folder,
        is_dir: false,
        size: 0,
        human_size: "—",
        modified: 0,
        ext: r.ext,
        kind: r.kind,
      }));
      tab.filtered = tab.entries;
      buildDisplayItems(tab);
      tab.selected = new Set();
      tab.anchor = -1;
      tab.focus = -1;
      tab.scrollTop = 0;
      if (tab.id === state.activeTabId) {
        syncActiveTabUI({ preserveFilterInput: true });
      }
    } catch (err) {
      if (tab.searchSeq === seq) showToast(String(err), "err");
    }
  }

  function renderFileCount() {
    const tab = activeTab();
    $("files-count").textContent = t(tab.searchMode ? "{n} coincidencias" : "{n} elementos", { n: tab.filtered.length });
  }

  function renderFilterHint() {
    const field = $("fx-filter-input");
    const deep = activeTab().searchMode;
    field.placeholder = t(deep ? "Buscar" : "Filtrar");
    field.title = t(deep ? "Buscar recursivo (*patron*) + Enter" : "Filtrar carpeta (Ctrl+F)");
    field.setAttribute("aria-label", field.title);
  }

  function syncActiveTabUI(opts = {}) {
    const tab = activeTab();
    renderTabs();
    renderBreadcrumbs(tab.path);
    renderViewLock();
    exitPathEdit();
    syncSidebarHighlights(tab.path);

    $("fx-back-btn").disabled = tab.histIndex <= 0;
    $("fx-fwd-btn").disabled = tab.histIndex >= tab.history.length - 1;
    $("fx-up-btn").disabled = !tab.parent;
    $("files-timing").textContent = formatMs(tab.elapsedMs);
    renderFileCount();

    const fbox = $("fx-filter-box");
    const finput = $("fx-filter-input");
    const keepFocus = opts.preserveFilterInput || document.activeElement === finput;
    fbox.dataset.mode = tab.searchMode ? "deep" : "filter";
    renderFilterHint();
    if (!keepFocus) {
      finput.value = tab.searchMode ? tab.searchQuery : tab.filterQuery;
    }
    $("fx-filter-clear").hidden = !(tab.searchMode || finput.value);

    const head = $("fx-cols-head");
    head.classList.toggle("search-cols", tab.searchMode);
    head.querySelector(".col-folder").hidden = !tab.searchMode;
    head.querySelectorAll(".fx-col-btn").forEach((b) => {
      const active = b.dataset.sort === tab.sort;
      b.classList.toggle("active", active);
      const ind = b.querySelector(".sort-ind");
      if (ind) ind.textContent = active ? ((tab.sortDir === 1) === ["nombre", "tipo"].includes(tab.sort) ? "↑" : "↓") : "";
    });

    const vp = $("fx-viewport");
    vp.scrollTop = tab.scrollTop;
    renderVirtualRows();
    updateSelectionUI();
    // La vista pudo cambiar desde otra pestaña u otra ventana
    if (tab.path && !tab.searchMode && !sameView(tab, viewFor(tab.path))) {
      loadTabDirectory(tab, tab.path, { pushHistory: false });
    }
  }

  function renderVirtualRows() {
    const tab = activeTab();
    const display = tab.displayItems && tab.displayItems.length
      ? tab.displayItems
      : tab.filtered.map((entry, entryIdx) => ({ isGroup: false, entry, entryIdx }));
    const vp = $("fx-viewport");
    const spacer = $("fx-spacer");
    const rowsEl = $("fx-rows");
    const emptyEl = $("fx-empty");

    if (tab.filtered.length === 0) {
      spacer.style.height = "0px";
      rowsEl.innerHTML = "";
      emptyEl.hidden = false;
      emptyEl.textContent = tab.searchMode
        ? t("Sin coincidencias en subcarpetas.")
        : tab.filterQuery
        ? t("Ningún archivo coincide con el filtro.")
        : t("Esta carpeta está vacía.");
      return;
    }

    emptyEl.hidden = true;
    const totalH = display.length * ROW_H;
    spacer.style.height = `${totalH}px`;

    const viewH = vp.clientHeight || 600;
    const scrollTop = vp.scrollTop;
    const startIdx = Math.max(0, Math.floor(scrollTop / ROW_H) - OVERSCAN);
    const endIdx = Math.min(display.length, Math.ceil((scrollTop + viewH) / ROW_H) + OVERSCAN);

    rowsEl.style.transform = `translateY(${startIdx * ROW_H}px)`;
    const searchCls = tab.searchMode ? " search-cols" : "";

    let html = "";
    for (let vis = startIdx; vis < endIdx; vis++) {
      const item = display[vis];
      if (item.isGroup) {
        html += `<div class="fx-group-row" role="presentation"><span>${escapeHtml(t(item.label))}</span><span class="fx-group-count">${item.count}</span></div>`;
        continue;
      }
      const i = item.entryIdx;
      const e = item.entry;
      const sel = tab.selected.has(e.full_path) ? " selected" : "";
      const foc = tab.focus === i ? " focused" : "";
      const dirCls = (e.is_dir ? " is-dir" : "") + (state.cutPaths.has(e.full_path) ? " cut" : "");
      const typeLabel = e.is_dir ? t("CARPETA") : (e.ext || t("ARCHIVO")).toUpperCase();
      const folderCell = tab.searchMode
        ? `<div class="fx-cell folder-cell mono" title="${escapeHtml(e.folder || "")}">${escapeHtml(e.folder || "")}</div>`
        : "";
      html += `
        <div class="fx-row${searchCls}${sel}${foc}${dirCls}" data-idx="${i}" data-vis="${vis}" role="option" aria-selected="${sel ? "true" : "false"}">
          <div class="fx-cell name-cell" title="${escapeHtml(e.full_path)}">
            <span class="fx-drag-handle" data-drag-idx="${i}">
              ${iconSvgForEntry(e)}
              <span class="fx-name-text">${escapeHtml(e.name)}</span>
            </span>
          </div>
          ${folderCell}
          <div class="fx-cell"><span class="file-ext-tag">${escapeHtml(typeLabel)}</span></div>
          <div class="fx-cell num mono">${escapeHtml(e.human_size)}</div>
          <div class="fx-cell num mono">${e.modified ? escapeHtml(formatDate(e.modified)) : "—"}</div>
        </div>`;
    }
    rowsEl.innerHTML = html;
  }

  const DATA_EXTS = ["csv", "tsv", "json", "jsonl", "xlsx", "xls", "ods"];
  const DOC_EXTS = ["md", "markdown", "html", "htm", "txt"];

  // Lote de Convertir al que pertenece un archivo, o null si no se puede convertir.
  function convertFamily(kind, ext) {
    if (["image", "video", "audio"].includes(kind)) return kind;
    const e = (ext || "").toLowerCase();
    if (DATA_EXTS.includes(e)) return "data";
    if (DOC_EXTS.includes(e)) return "doc";
    return e === "zip" ? "zip" : null;
  }

  function isConvertible(entry) {
    return !entry.is_dir && convertFamily(entry.kind, entry.ext) !== null;
  }

  function getSelectedEntries(tab) {
    if (tab.selected.size === 0) return [];
    return tab.filtered.filter((e) => tab.selected.has(e.full_path));
  }

  // El archivo sobre el que actúan «Abrir», «Mostrar» o la huella: el del foco si está seleccionado.
  function currentEntry(tab) {
    const focused = tab.filtered[tab.focus];
    if (focused && (tab.selected.size === 0 || tab.selected.has(focused.full_path))) return focused;
    return getSelectedEntries(tab)[0] || focused || null;
  }

  function moveFocusTo(index, extend) {
    const tab = activeTab();
    if (!tab.filtered.length) return;
    const next = clamp(index, 0, tab.filtered.length - 1);
    if (extend) {
      if (tab.anchor < 0) tab.anchor = tab.focus >= 0 ? tab.focus : next;
      const [a, b] = next >= tab.anchor ? [tab.anchor, next] : [next, tab.anchor];
      tab.selected = new Set(tab.filtered.slice(a, b + 1).map((e) => e.full_path));
    } else {
      tab.selected = new Set([tab.filtered[next].full_path]);
      tab.anchor = next;
    }
    tab.focus = next;
    ensureIndexVisible(next);
    renderVirtualRows();
    updateSelectionUI();
  }

  function clearSelection() {
    const tab = activeTab();
    tab.selected = new Set();
    tab.focus = tab.anchor = -1;
    renderVirtualRows();
    updateSelectionUI();
  }

  // Escribir en la lista salta al nombre; repetir una letra recorre los que empiezan por ella.
  function typeAhead(char) {
    const tab = activeTab();
    const now = performance.now();
    const previous = now - state.typeAheadAt < 900 ? state.typeAhead : "";
    state.typeAheadAt = now;
    state.typeAhead = previous + foldSearchText(char);
    const repeated = [...state.typeAhead].every((c) => c === state.typeAhead[0]);
    const needle = repeated ? state.typeAhead[0] : state.typeAhead;
    const from = Math.max(0, tab.focus + (repeated || !previous ? 1 : 0));
    const total = tab.filtered.length;
    for (let i = 0; i < total; i++) {
      const idx = (from + i) % total;
      const entry = tab.filtered[idx];
      if ((entry.folded ??= foldSearchText(entry.name)).startsWith(needle)) return moveFocusTo(idx, false);
    }
  }

  function ensureIndexVisible(idx) {
    const tab = activeTab();
    const vp = $("fx-viewport");
    const vis = tab.displayItems?.length
      ? tab.displayItems.findIndex((it) => !it.isGroup && it.entryIdx === idx)
      : idx;
    const rowIdx = vis >= 0 ? vis : idx;
    const top = rowIdx * ROW_H;
    const bot = top + ROW_H;
    if (top < vp.scrollTop) vp.scrollTop = top;
    else if (bot > vp.scrollTop + vp.clientHeight) vp.scrollTop = bot - vp.clientHeight;
  }

  function updateSelectionUI() {
    const tab = activeTab();
    const sel = getSelectedEntries(tab);
    const n = sel.length;
    const focused = currentEntry(tab);

    $("fx-rename-btn").disabled = n === 0;
    $("fx-rename-btn").title = n > 1 ? t("Renombrar en lote ({n} elementos, F2)", { n }) : t("Renombrar (F2)");
    $("fx-trash-btn").disabled = n === 0;

    const totalSize = sel.reduce((acc, e) => acc + (e.is_dir ? 0 : (e.size || 0)), 0);
    $("fx-sel-status").textContent = n === 0
      ? t("Sin selección")
      : n === 1
      ? t("1 seleccionado · {what}", { what: sel[0].is_dir ? t("carpeta") : formatBytes(sel[0].size) })
      : t("{n} seleccionados · {what}", { n, what: formatBytes(totalSize) });

    const convFiles = sel.filter(isConvertible);
    const pdfFiles = sel.filter((e) => !e.is_dir && e.kind === "pdf");
    const isSingleZip = sel.length === 1 && !sel[0].is_dir && sel[0].ext === "zip";
    $("fx-zip-create-btn").hidden = sel.length === 0;
    $("fx-zip-extract-btn").hidden = !isSingleZip;
    if ($("ctx-zip-extract")) $("ctx-zip-extract").hidden = !isSingleZip;
    $("fx-send-convert-btn").hidden = convFiles.length === 0;
    $("fx-send-convert-btn").textContent = convFiles.length > 1
      ? t("A Convertir ({n})", { n: convFiles.length })
      : t("A Convertir");
    $("fx-send-pdf-btn").hidden = pdfFiles.length === 0;
    $("fx-send-pdf-btn").textContent = pdfFiles.length > 1
      ? t("A PDF ({n})", { n: pdfFiles.length })
      : t("A PDF");

    $("detail-open-btn").disabled = !focused;
    $("detail-reveal-btn").disabled = !focused;
    $("detail-copy-btn").disabled = n === 0;
    $("detail-trash-btn").disabled = n === 0;
    $("detail-hash-btn").disabled = !focused || focused.is_dir;
    $("detail-send-convert").disabled = convFiles.length === 0;
    $("detail-send-pdf").disabled = pdfFiles.length === 0;

    renderQuickLook(focused);
  }

  async function renderQuickLook(entry) {
    const key = entry ? [entry.full_path, entry.modified, entry.size, state.lang, state.quickLookOpen].join("|") : "";
    if (key && key === state.quickLookKey) return;
    state.quickLookKey = key;
    $("detail-hash-box").hidden = true;
    const reqId = ++state.quickLookReqId;

    if (!entry) {
      $("file-detail-empty").hidden = false;
      $("file-detail-body").hidden = true;
      $("ql-timing").textContent = "";
      return;
    }

    $("file-detail-empty").hidden = true;
    $("file-detail-body").hidden = false;
    $("detail-name").textContent = entry.name;
    $("detail-path").textContent = entry.full_path;
    $("ql-stage").hidden = true;
    $("ql-img-wrap").hidden = true;
    $("ql-text").hidden = true;
    $("ql-pdf-card").hidden = true;

    const baseRows = [
      ["Tipo", entry.is_dir ? t("Carpeta") : entry.kind || t("archivo")],
      ["Extensión", entry.is_dir ? "—" : (entry.ext || "—").toUpperCase()],
      ["Tamaño", entry.human_size],
    ];
    $("detail-kv").innerHTML = baseRows.map(([k, v]) => `<dt>${t(k)}</dt><dd class="mono">${escapeHtml(v)}</dd>`).join("");

    if (!state.quickLookOpen || entry.is_dir || !invoke) {
      $("ql-timing").textContent = "";
      return;
    }

    try {
      const ql = await invoke("quick_look", { path: entry.full_path });
      if (reqId !== state.quickLookReqId) return;
      $("ql-timing").textContent = formatMs(ql.elapsed_ms);

      const rows = [...baseRows];
      if (ql.media_url && ql.kind === "image") {
        $("ql-img").src = ql.media_url;
        $("ql-img-wrap").hidden = false;
        $("ql-stage").hidden = false;
      }
      if (ql.image) {
        rows.push(["Dimensiones", `${ql.image.width} × ${ql.image.height}`]);
        rows.push(["Canal alfa", ql.image.has_alpha ? t("Sí") : "No"]);
      } else if (ql.pdf) {
        const thumb = $("ql-pdf-thumb");
        if (thumb) {
          if (ql.media_url) {
            thumb.src = ql.media_url;
            thumb.hidden = false;
          } else {
            thumb.hidden = true;
          }
        }
        $("ql-pdf-pages").textContent = tn(ql.pdf.pages, "{n} página", "{n} páginas");
        $("ql-pdf-title").textContent = ql.pdf.title || ql.name;
        $("ql-pdf-card").hidden = false;
        $("ql-stage").hidden = false;
        rows.push(["Páginas", String(ql.pdf.pages)]);
        if (ql.pdf.author) rows.push(["Autor", ql.pdf.author]);
        if (ql.pdf.producer) rows.push(["Productor", ql.pdf.producer]);
        if (ql.pdf.encrypted) rows.push(["Protección", t("Cifrado")]);
      } else if (ql.video) {
        rows.push(["Resolución", `${ql.video.width} × ${ql.video.height}`]);
        rows.push(["Duración", `${ql.video.duration_secs.toFixed(1)} s`]);
        rows.push(["FPS", `${ql.video.fps.toFixed(2)}`]);
        rows.push(["Códec", ql.video.video_codec.toUpperCase()]);
        if (ql.video.is_hdr) rows.push(["Rango", "HDR"]);
      } else if (ql.text_preview != null) {
        $("ql-text").textContent = ql.text_preview + (ql.text_truncated ? `\n\n${t("[… truncado a 16 KB]")}` : "");
        $("ql-text").hidden = false;
        $("ql-stage").hidden = false;
      }
      if (ql.table) {
        rows.push(["Tabla", t("{rows} filas × {cols} col.", { rows: ql.table.rows, cols: ql.table.columns })]);
        if (ql.table.headers?.length) {
          rows.push(["Columnas", ql.table.headers.slice(0, 6).join(", ")]);
        }
      }
      if (ql.error) rows.push(["Aviso", ql.error]);
      $("detail-kv").innerHTML = rows.map(([k, v]) => `<dt>${t(k)}</dt><dd class="mono">${escapeHtml(v)}</dd>`).join("");
    } catch (_) {}
  }

  function toggleQuickLook() {
    state.quickLookOpen = !state.quickLookOpen;
    $("fx-shell").dataset.preview = state.quickLookOpen ? "true" : "false";
    $("fx-quicklook-btn").setAttribute("aria-pressed", state.quickLookOpen ? "true" : "false");
    updateSelectionUI();
  }

  // ========= OPERACIONES DE ARCHIVOS (Win32) =========
  async function actionRenameSelected() {
    const tab = activeTab();
    const sel = getSelectedEntries(tab);
    if (sel.length === 0) return;
    if (sel.length > 1) {
      openBatchRenameModal(sel.map((e) => e.full_path));
      return;
    }
    const entry = sel[0];
    const nextName = await askInputModal(t("Renombrar elemento"), entry.name);
    if (!nextName || nextName.trim() === entry.name) return;
    try {
      const renamed = await invoke("rename_file", { path: entry.full_path, newName: nextName.trim() });
      relocateViews([[entry.full_path, renamed]]);
      showToast(t("Renombrado a «{name}» · Ctrl+Z para deshacer", { name: nextName.trim() }), "ok");
      await loadTabDirectory(tab, tab.path, { pushHistory: false, selectPath: renamed });
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  function closeBatchRenameModal() {
    clearTimeout(state.batchRenameTimer);
    state.batchRenamePaths = [];
    state.batchRenamePlan = null;
    $("batch-rename-backdrop").hidden = true;
  }

  async function refreshBatchRenamePreview() {
    if (!invoke || !state.batchRenamePaths.length) return;
    const tpl = $("br-template").value;
    try {
      const plan = await invoke("batch_rename_plan", {
        paths: state.batchRenamePaths,
        template: tpl,
      });
      state.batchRenamePlan = plan;
      const errBox = $("br-errors");
      if (plan.errors && plan.errors.length) {
        errBox.textContent = plan.errors.join(" · ");
        errBox.hidden = false;
      } else {
        errBox.textContent = "";
        errBox.hidden = true;
      }
      $("br-preview-body").innerHTML = plan.items
        .map((it) => {
          const cls = it.error ? "br-row-err" : !it.changed ? "br-row-same" : "";
          const right = it.error ? `${it.new_name} (${it.error})` : it.new_name;
          return `<tr class="${cls}"><td class="mono">${escapeHtml(it.old_name)}</td><td class="br-arrow">→</td><td class="mono">${escapeHtml(right)}</td></tr>`;
        })
        .join("");
      $("br-apply").disabled = !(plan.ok && plan.has_changes);
    } catch (err) {
      $("br-errors").textContent = String(err);
      $("br-errors").hidden = false;
      $("br-apply").disabled = true;
    }
  }

  function openBatchRenameModal(paths, initialTemplate = "{nombre}_{n:03}") {
    if (!paths || paths.length < 2) return;
    state.batchRenamePaths = paths.slice();
    state.batchRenamePlan = null;
    $("br-title").textContent = t("Renombrar en lote ({n} elementos)", { n: paths.length });
    $("br-template").value = initialTemplate;
    $("br-errors").hidden = true;
    $("br-apply").disabled = true;
    $("batch-rename-backdrop").hidden = false;
    refreshBatchRenamePreview();
    requestAnimationFrame(() => {
      $("br-template").focus();
      $("br-template").select();
    });
  }

  async function applyBatchRename() {
    if (!invoke || !state.batchRenamePaths.length) return;
    const tpl = $("br-template").value;
    try {
      const res = await invoke("batch_rename_apply", {
        paths: state.batchRenamePaths,
        template: tpl,
      });
      relocateViews(res.renamed);
      closeBatchRenameModal();
      showToast(tn(res.count, "{n} elemento renombrado · Ctrl+Z para deshacer", "{n} elementos renombrados · Ctrl+Z para deshacer"), "ok");
      const tab = activeTab();
      await loadTabDirectory(tab, tab.path, { pushHistory: false, selectPath: res.renamed.map((pair) => pair[1]) });
      return res;
    } catch (err) {
      $("br-errors").textContent = String(err);
      $("br-errors").hidden = false;
      showToast(String(err), "err");
      return null;
    }
  }

  async function actionDuplicateSelected() {
    const tab = activeTab();
    const sel = getSelectedEntries(tab);
    if (!sel.length || !invoke) return;
    try {
      const res = await invoke("duplicate_files", { paths: sel.map((e) => e.full_path) });
      const skip = res.skipped_cloud ? t(" ({n} solo-nube omitidos)", { n: res.skipped_cloud }) : "";
      showToast(tn(res.created.length, "{n} copia creada{skip}", "{n} copias creadas{skip}", { skip }), "ok");
      await loadTabDirectory(tab, tab.path, { pushHistory: false, selectPath: res.created });
      return res;
    } catch (err) {
      showToast(String(err), "err");
      return null;
    }
  }

  async function actionUndoLast() {
    if (!invoke) return null;
    try {
      const res = await invoke("undo_last_action");
      relocateViews(res.restored);
      const kind = res.undone.length === 0 && res.skipped.length > 0 ? "err" : "ok";
      showToast(res.summary, kind);
      const tab = activeTab();
      if (state.view === "files" && tab.path) {
        await loadTabDirectory(tab, tab.path, { pushHistory: false });
      }
      return res;
    } catch (err) {
      showToast(String(err), "err");
      return null;
    }
  }

  function closeTabById(id) {
    if (state.tabs.length <= 1) return;
    const idx = state.tabs.findIndex((t) => t.id === id);
    if (idx < 0) return;
    const removed = state.tabs[idx];
    if (removed.path) {
      state.closedTabs.push(removed.path);
      if (state.closedTabs.length > 20) state.closedTabs.shift();
    }
    state.tabs.splice(idx, 1);
    if (state.activeTabId === id) {
      state.activeTabId = state.tabs[Math.max(0, idx - 1)].id;
    }
    syncActiveTabUI();
  }

  function openInNewTab(path) {
    activeTab().scrollTop = $("fx-viewport").scrollTop;
    const nt = makeTab(path);
    state.tabs.push(nt);
    state.activeTabId = nt.id;
    return loadTabDirectory(nt, path);
  }

  function reopenClosedTab() {
    const path = state.closedTabs.pop();
    if (!path) {
      showToast(t("No hay pestañas cerradas para reabrir."));
      return false;
    }
    const nt = makeTab(path);
    state.tabs.push(nt);
    state.activeTabId = nt.id;
    loadTabDirectory(nt, path);
    return true;
  }

  async function revealFileInExplorerTab(filePath) {
    const clean = String(filePath || "").trim();
    state.viewerOnly = false;
    $("shell").classList.remove("viewer-only");
    setView("files");
    if (!clean) return;
    const sepIdx = Math.max(clean.lastIndexOf("\\"), clean.lastIndexOf("/"));
    const dir = sepIdx > 0 ? clean.slice(0, sepIdx) : (state.boot?.default_dir || "");
    const targetDir = /^[A-Za-z]:$/.test(dir) ? `${dir}\\` : dir;
    const tab = activeTab();
    tab.searchMode = false;
    tab.filterQuery = "";
    await loadTabDirectory(tab, targetDir, { selectPath: clean });
  }

  // ========= PALETA «IR A CARPETA» (Ctrl+P) Y ATAJOS (F1) =========
  function resolveDirectGoToPath(raw) {
    const q = raw.trim();
    if (!q) return null;
    const tab = activeTab();
    const home = state.boot?.default_dir || "";
    if (q === "..") {
      return tab.parent || null;
    }
    if (q === "~" || q.startsWith("~/") || q.startsWith("~\\")) {
      if (!home) return null;
      const tail = q.slice(1).replace(/^[\\/]+/, "");
      return tail ? `${home.replace(/[\\/]+$/, "")}\\${tail.replace(/\//g, "\\")}` : home;
    }
    if (/^[A-Za-z]:[\\/]/.test(q) || /^\\\\/.test(q)) {
      return q;
    }
    if (/^[A-Za-z]:$/.test(q)) {
      return `${q}\\`;
    }
    if (q.startsWith("..\\") || q.startsWith("../")) {
      let base = (tab.path || home).replace(/[\\/]+$/, "");
      const parts = q.split(/[\\/]/);
      for (const seg of parts) {
        if (!seg || seg === ".") continue;
        if (seg === "..") {
          const i = Math.max(base.lastIndexOf("\\"), base.lastIndexOf("/"));
          if (i > 1) base = base.slice(0, i);
        } else {
          base = `${base}\\${seg}`;
        }
      }
      return /^[A-Za-z]:$/.test(base) ? `${base}\\` : base;
    }
    if (q.includes("\\") || q.includes("/")) {
      const base = (tab.path || home).replace(/[\\/]+$/, "");
      return `${base}\\${q.replace(/\//g, "\\")}`;
    }
    return null;
  }

  function buildGoToCandidates(query) {
    const raw = String(query || "").trim();
    const folded = foldSearchText(raw);
    const tokens = folded.split(/\s+/).filter(Boolean);
    const items = [];
    const seen = new Set();

    const direct = resolveDirectGoToPath(raw);
    if (direct) {
      const key = direct.replace(/[\\/]+$/, "").toLowerCase();
      seen.add(key);
      items.push({
        label: raw === ".." ? t("Carpeta superior (..)") : t("Ir a «{path}»", { path: raw }),
        path: direct,
        kind: "Ruta",
        score: 1000,
      });
    }

    const pushCandidate = (label, path, kind, baseScore) => {
      if (!path) return;
      const key = path.replace(/[\\/]+$/, "").toLowerCase();
      if (seen.has(key)) return;
      const hay = foldSearchText(`${label} ${path}`);
      if (tokens.length > 0 && !tokens.every((tk) => hay.includes(tk))) return;
      seen.add(key);
      let score = baseScore;
      if (folded && foldSearchText(label).startsWith(folded)) score += 40;
      items.push({ label, path, kind, score });
    };

    const tab = activeTab();
    if (tab?.parent) {
      pushCandidate(t("Carpeta superior (..)"), tab.parent, "Subir", 160);
    }
    for (const q of state.quickPlaces) {
      pushCandidate(t(q.label), q.path, "Lugar", 140);
    }
    for (const d of state.drives) {
      pushCandidate(`${d.letter}: ${d.label}`, d.path, "Unidad", 120);
    }
    for (const r of state.recentDirs) {
      pushCandidate(tabDisplayTitle(r.path), r.path, "Reciente", 100 + Math.min(20, r.visits || 0));
    }

    items.sort((a, b) => b.score - a.score);
    return items.slice(0, 40);
  }

  function renderGoToList() {
    const ul = $("goto-list");
    const items = state.gotoItems;
    if (!items.length) {
      ul.innerHTML = `<li class="meta" style="padding:14px 10px">${t("Sin carpetas coincidentes. Escribe una ruta absoluta, «..» o «~».")}</li>`;
      $("goto-count").textContent = "0";
      return;
    }
    state.gotoIdx = clamp(state.gotoIdx, 0, items.length - 1);
    $("goto-count").textContent = `${state.gotoIdx + 1}/${items.length}`;
    ul.innerHTML = items
      .map((it, idx) => `
        <li>
          <button class="palette-item${idx === state.gotoIdx ? " active" : ""}" data-goto-idx="${idx}" type="button">
            <span class="palette-item-main">
              <span class="palette-item-title">${escapeHtml(it.label)}</span>
              <span class="palette-item-path mono">${escapeHtml(it.path)}</span>
            </span>
            <span class="palette-kind mono">${escapeHtml(t(it.kind))}</span>
          </button>
        </li>`)
      .join("");
    const act = ul.querySelector(".palette-item.active");
    if (act) act.scrollIntoView({ block: "nearest" });
  }

  async function openGoToPalette() {
    if (!state.placesLoaded) await loadPlacesAndDrivesDeferred();
    state.gotoOpen = true;
    $("goto-backdrop").hidden = false;
    $("goto-input").value = "";
    state.gotoIdx = 0;
    state.gotoItems = buildGoToCandidates("");
    renderGoToList();
    requestAnimationFrame(() => {
      $("goto-input").focus();
      $("goto-input").select();
    });
  }

  function closeGoToPalette() {
    state.gotoOpen = false;
    $("goto-backdrop").hidden = true;
  }

  async function confirmGoTo(newTab = false, explicitIdx = null) {
    const idx = explicitIdx != null ? explicitIdx : state.gotoIdx;
    const item = state.gotoItems[idx];
    if (!item) return;
    closeGoToPalette();
    if (state.view !== "files") setView("files");
    if (newTab) {
      const nt = makeTab(item.path);
      state.tabs.push(nt);
      state.activeTabId = nt.id;
      await loadTabDirectory(nt, item.path);
    } else {
      await loadTabDirectory(activeTab(), item.path);
    }
  }

  function openShortcutsModal(force = null) {
    const next = force == null ? !state.shortcutsOpen : !!force;
    state.shortcutsOpen = next;
    $("shortcuts-backdrop").hidden = !next;
  }

  async function actionCreateFolder() {
    const tab = activeTab();
    if (!tab.path) return;
    const name = await askInputModal(t("Nueva carpeta"), t("Nueva carpeta"));
    if (!name || !name.trim()) return;
    try {
      const created = await invoke("create_directory", { parent: tab.path, name: name.trim() });
      showToast(t("Carpeta «{name}» creada", { name: name.trim() }), "ok");
      await loadTabDirectory(tab, tab.path, { pushHistory: false, selectPath: created });
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  async function actionTrashSelected() {
    const tab = activeTab();
    const sel = getSelectedEntries(tab);
    if (!sel.length) return;
    try {
      const count = await invoke("trash_files", { paths: sel.map((e) => e.full_path) });
      showToast(tn(count, "{n} elemento enviado a la Papelera", "{n} elementos enviados a la Papelera"), "ok");
    } catch (err) {
      showToast(String(err), "err");
    }
    // También tras un fallo: Windows puede haber movido ya una parte
    await loadTabDirectory(tab, tab.path, { pushHistory: false, silent: !tab.searchMode });
  }

  function setCutPaths(paths) {
    state.cutPaths = new Set(paths);
    renderVirtualRows();
  }

  function actionCutSelected() {
    const paths = getSelectedEntries(activeTab()).map((e) => e.full_path);
    if (!paths.length) return;
    setCutPaths(paths);
    showToast(tn(paths.length, "{n} elemento cortado · Ctrl+V en la carpeta de destino", "{n} elementos cortados · Ctrl+V en la carpeta de destino"));
  }

  const parentOf = (path) => path.slice(0, Math.max(path.lastIndexOf("\\"), path.lastIndexOf("/")));

  async function actionPasteCut() {
    const tab = activeTab();
    if (state.moving || !tab.path) return;
    if (!state.cutPaths.size) {
      showToast(t("No hay nada cortado. Usa Ctrl+X sobre los archivos que quieras mover."));
      return;
    }
    const dest = tab.path;
    const destKey = pathKey(dest);
    const cut = [...state.cutPaths];
    if (cut.some((p) => destKey === pathKey(p) || destKey.startsWith(`${pathKey(p)}\\`))) {
      showToast(t("Una carpeta no se puede mover dentro de sí misma."), "err");
      return;
    }
    const paths = cut.filter((p) => pathKey(parentOf(p)) !== destKey);
    if (!paths.length) {
      setCutPaths([]);
      showToast(t("Ya están en esta carpeta."));
      return;
    }
    state.moving = true;
    const clipboard = state.cutPaths;
    let moved = [];
    try {
      const { steps, error } = await invoke("move_files", { paths, destDir: dest });
      moved = steps.map((s) => s.to);
      relocateViews(steps.map((s) => [s.from, s.to]));
      if (state.cutPaths === clipboard) setCutPaths(paths.slice(steps.length));
      if (error) {
        showToast(steps.length
          ? t("Movidos {done} de {total}. El resto sigue cortado. {error}", { done: steps.length, total: paths.length, error })
          : error, "err");
      } else {
        const renamed = steps.filter((s) => s.collision_renamed).length;
        const note = renamed ? ` · ${tn(renamed, "{n} con otro nombre porque ya existía", "{n} con otro nombre porque ya existían")}` : "";
        showToast(tn(steps.length, "{n} elemento movido · Ctrl+Z para deshacer", "{n} elementos movidos · Ctrl+Z para deshacer") + note, "ok");
      }
    } catch (err) {
      showToast(String(err), "err");
    } finally {
      state.moving = false;
    }
    // El usuario puede haber cambiado de carpeta mientras se movían
    if (tab.path === dest) await loadTabDirectory(tab, dest, { pushHistory: false, selectPath: moved });
  }

  async function actionCopyPaths() {
    const paths = getSelectedEntries(activeTab()).map((e) => e.full_path);
    if (!paths.length) return;
    if (await copyPlainText(paths.join("\r\n"))) showToast(tn(paths.length, "Ruta copiada", "{n} rutas copiadas"), "ok");
    else showToast(t("No se pudo copiar la ruta."), "err");
  }

  async function actionCopySelected() {
    const tab = activeTab();
    const sel = getSelectedEntries(tab);
    if (!sel.length) return;
    try {
      await invoke("copy_to_clipboard", { paths: sel.map((e) => e.full_path) });
      if (state.cutPaths.size) setCutPaths([]);
      showToast(tn(sel.length, "{n} archivo copiado", "{n} archivos copiados"), "ok");
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  async function actionZipCreateSelected() {
    const tab = activeTab();
    const sel = getSelectedEntries(tab);
    if (!sel.length) return;
    try {
      const res = await invoke("zip_create_cmd", {
        paths: sel.map((e) => e.full_path),
        output: null,
      });
      const skip = res.skipped_cloud ? t(" ({n} solo-nube omitidos)", { n: res.skipped_cloud }) : "";
      showToast(tn(res.files, "ZIP creado ({n} archivo, {size}){skip}", "ZIP creado ({n} archivos, {size}){skip}", { size: formatBytes(res.output_bytes), skip }), "ok");
      await loadTabDirectory(tab, tab.path, { pushHistory: false, selectPath: res.output });
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  async function actionZipExtractSelected() {
    const tab = activeTab();
    const sel = getSelectedEntries(tab);
    if (sel.length !== 1 || sel[0].is_dir || sel[0].ext !== "zip") return;
    try {
      const res = await invoke("zip_extract_cmd", {
        path: sel[0].full_path,
        outputDir: null,
      });
      showToast(tn(res.files, "Extraído {n} archivo en «{dir}»", "Extraídos {n} archivos en «{dir}»", { dir: tabDisplayTitle(res.output_dir) }), "ok");
      await loadTabDirectory(tab, tab.path, { pushHistory: false, selectPath: res.output_dir });
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  // ========= VISOR INTEGRADO (FOTO NIVEL ZEIGER / AUDIO ESTILO UNTITLED / VIDEO MEJORADO) =========
  function stopAudioRaf() {
    if (state.viewerAudio.rafId) {
      cancelAnimationFrame(state.viewerAudio.rafId);
      state.viewerAudio.rafId = 0;
    }
  }

  function setViewerFocus(on) {
    state.viewerFocus = !!on;
    $("view-viewer").classList.toggle("viewer-focus", state.viewerFocus);
    $("vt-focus").setAttribute("aria-pressed", state.viewerFocus ? "true" : "false");
    if (state.viewerDesc?.kind === "image") {
      requestAnimationFrame(() => {
        if (state.viewerPhoto.fitMode) resetPhotoTransform(false);
        else applyPhotoTransform();
      });
    } else if (state.viewerDesc?.kind === "audio") {
      requestAnimationFrame(drawAudioWaveform);
    }
  }

  // Giro, espejo y recorte pendientes de guardar; vacío si la foto está como en el disco.
  function photoEditKey() {
    const { rot, flipH, crop } = state.viewerPhoto;
    return rot || flipH || crop ? JSON.stringify([rot, flipH, crop]) : "";
  }

  function updateViewerToolbar() {
    const desc = state.viewerDesc;
    const kind = desc && !desc.cloud_only ? desc.kind : null;
    const sibs = state.viewerSiblings;
    const hasSibs = sibs.items.length > 1;
    $("vt-nav-group").hidden = !kind || kind === "pdf" || sibs.items.length === 0;
    $("vt-prev").disabled = !hasSibs;
    $("vt-next").disabled = !hasSibs;
    $("vt-counter").textContent = sibs.items.length
      ? `${sibs.index + 1} / ${sibs.items.length}`
      : "";
    $("vt-photo-group").hidden = kind !== "image";
    $("vt-pdf-group").hidden = kind !== "pdf";
    $("vt-video-group").hidden = kind !== "video";
    $("vt-common-group").hidden = !desc;
    $("vt-focus").setAttribute("aria-pressed", state.viewerFocus ? "true" : "false");
    const photo = state.viewerPhoto;
    $("vt-eyedropper").setAttribute("aria-pressed", photo.eyedropper ? "true" : "false");
    $("vt-flip-h").setAttribute("aria-pressed", photo.flipH ? "true" : "false");
    $("vt-crop").setAttribute("aria-pressed", photo.crop ? "true" : "false");
    $("vt-edit").setAttribute("aria-pressed", photo.editing ? "true" : "false");
    $("viewer-edit-bar").hidden = kind !== "image" || !photo.editing || photo.cropping;
    const edit = photoEditKey();
    $("vt-photo-save").hidden = kind !== "image" || photo.cropping || !edit || edit === photo.savedEdit;
    $("vt-pdf-sign").setAttribute("aria-pressed", state.sign.placing ? "true" : "false");
    $("vt-vid-queue").setAttribute("aria-pressed", state.viewerQueueOpen ? "true" : "false");
    $("audio-queue-btn").setAttribute("aria-pressed", state.viewerQueueOpen ? "true" : "false");
    $("vt-vid-repeat").setAttribute("aria-pressed", state.viewerVideo.repeat ? "true" : "false");
    const vs = state.viewerVideo.speeds[state.viewerVideo.speedIdx];
    $("vt-vid-speed").textContent = `${decimal(vs)}×`;

    if (kind === "pdf") {
      const pdf = state.viewerPdf;
      $("vt-pdf-prev").disabled = pdf.page <= 1;
      $("vt-pdf-next").disabled = pdf.page >= pdf.pageCount;
      $("vt-pdf-page-input").max = String(pdf.pageCount);
      if (document.activeElement !== $("vt-pdf-page-input")) {
        $("vt-pdf-page-input").value = String(pdf.page);
      }
      $("vt-pdf-page-total").textContent = `/ ${pdf.pageCount}`;
      $("vt-pdf-zoom-label").textContent = `${Math.round(pdf.scale * 100)}%`;
      $("vt-pdf-theme").setAttribute("aria-pressed", pdf.darkPaper ? "true" : "false");
      $("vt-pdf-theme").textContent = pdf.darkPaper ? t("Oscuro") : t("Papel");
      $("vt-pdf-search").setAttribute("aria-pressed", pdf.searchOpen ? "true" : "false");
      $("vt-pdf-thumbs").setAttribute("aria-pressed", pdf.thumbsOpen ? "true" : "false");
    }
  }

  function renderViewerQueue() {
    const drawer = $("viewer-queue-drawer");
    const list = $("viewer-queue-list");
    const sibs = state.viewerSiblings;
    const kind = state.viewerDesc?.kind;
    if (!kind || (kind !== "audio" && kind !== "video")) {
      drawer.hidden = true;
      return;
    }
    drawer.hidden = !state.viewerQueueOpen;
    $("viewer-queue-title").textContent = kind === "audio" ? t("Cola de audio") : t("Cola de vídeo");
    $("viewer-queue-count").textContent = String(sibs.items.length);
    if (!state.viewerQueueOpen) return;
    list.innerHTML = sibs.items
      .map((item, idx) => {
        const active = idx === sibs.index ? " active" : "";
        return `<li><button class="vq-item${active}" data-vq-idx="${idx}" type="button" title="${escapeHtml(item.path)}"><span class="vq-idx mono">${idx + 1}</span><span class="vq-name">${escapeHtml(item.name)}</span></button></li>`;
      })
      .join("");
    const activeBtn = list.querySelector(".vq-item.active");
    if (activeBtn) activeBtn.scrollIntoView({ block: "nearest" });
  }

  function toggleViewerQueue(force = null) {
    const kind = state.viewerDesc?.kind;
    if (kind !== "audio" && kind !== "video") return;
    state.viewerQueueOpen = force == null ? !state.viewerQueueOpen : !!force;
    updateViewerToolbar();
    renderViewerQueue();
  }

  function preloadImageNeighbors() {
    const sibs = state.viewerSiblings;
    if (sibs.kind !== "image" || !sibs.items.length) return;
    const cache = state.viewerPreloadCache;
    let missingNearbyUrl = false;
    const offsets = [-1, 1, -2, 2, -3, 3, -4, 4];
    for (const off of offsets) {
      const idx = sibs.index + off;
      if (idx < 0 || idx >= sibs.items.length) continue;
      const item = sibs.items[idx];
      if (!item.media_url) {
        missingNearbyUrl = true;
        continue;
      }
      if (!cache.has(item.media_url)) {
        const pre = new Image();
        pre.crossOrigin = "anonymous";
        pre.decoding = "async";
        pre.src = item.media_url;
        cache.set(item.media_url, pre);
        if (cache.size > 16) {
          const oldest = cache.keys().next().value;
          cache.delete(oldest);
        }
      }
    }
    if (missingNearbyUrl && state.viewerDesc?.path && invoke) {
      const reqId = state.viewerReqId;
      invoke("list_media_siblings", { path: state.viewerDesc.path, kind: "image" })
        .then((res) => {
          if (state.viewerReqId !== reqId) return;
          state.viewerSiblings = { kind: "image", index: res.index, items: res.items };
          updateViewerToolbar();
          for (const off of offsets) {
            const idx = res.index + off;
            const url = res.items[idx]?.media_url;
            if (url && !cache.has(url)) {
              const pre = new Image();
              pre.crossOrigin = "anonymous";
              pre.decoding = "async";
              pre.src = url;
              cache.set(url, pre);
              if (cache.size > 16) {
                const oldest = cache.keys().next().value;
                cache.delete(oldest);
              }
            }
          }
        })
        .catch(() => {});
    }
  }

  function loadViewerSiblings(desc, reqId) {
    if (!invoke || !desc || desc.cloud_only || !["image", "audio", "video"].includes(desc.kind)) {
      state.viewerSiblings = { kind: null, index: 0, items: [] };
      updateViewerToolbar();
      renderViewerQueue();
      return;
    }
    const prev = state.viewerSiblings;
    if (prev.kind === desc.kind && prev.items.length) {
      const hit = prev.items.findIndex((it) => it.path.toLowerCase() === desc.path.toLowerCase());
      if (hit >= 0) {
        prev.index = hit;
        if (desc.media_url) prev.items[hit].media_url = desc.media_url;
        updateViewerToolbar();
        renderViewerQueue();
        if (desc.kind === "image") preloadImageNeighbors();
        if (desc.kind === "audio") updateAudioTrackMeta();
        return;
      }
    }
    invoke("list_media_siblings", { path: desc.path, kind: desc.kind })
      .then((res) => {
        if (state.viewerReqId !== reqId) return;
        state.viewerSiblings = { kind: desc.kind, index: res.index, items: res.items };
        updateViewerToolbar();
        renderViewerQueue();
        if (desc.kind === "image") preloadImageNeighbors();
        if (desc.kind === "audio") updateAudioTrackMeta();
      })
      .catch(() => {});
  }

  async function navigateViewerSibling(delta, opts = {}) {
    const sibs = state.viewerSiblings;
    if (!sibs.items.length) return;
    const len = sibs.items.length;
    if (len <= 1) {
      if (opts.fromEnded && state.viewerDesc?.kind === "audio" && state.viewerAudio.repeat !== "off") {
        const aud = $("viewer-audio");
        aud.currentTime = 0;
        aud.play().catch(() => {});
      }
      return;
    }
    let nextIdx;
    if (state.viewerDesc?.kind === "audio" && state.viewerAudio.shuffle && delta > 0) {
      do {
        nextIdx = Math.floor(Math.random() * len);
      } while (nextIdx === sibs.index);
    } else {
      const raw = sibs.index + delta;
      if (raw < 0 || raw >= len) {
        if (opts.wrap || (state.viewerDesc?.kind === "audio" && state.viewerAudio.repeat === "all")) {
          nextIdx = ((raw % len) + len) % len;
        } else {
          showViewerHud(raw < 0 ? t("Primer elemento") : t("Último elemento"));
          return;
        }
      } else {
        nextIdx = raw;
      }
    }
    sibs.index = nextIdx;
    const target = sibs.items[nextIdx];
    if (!target) return;
    try {
      await openInViewer(target.path);
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  async function trashCurrentViewerItem() {
    const desc = state.viewerDesc;
    if (!desc || !invoke) return;
    try {
      await invoke("trash_files", { paths: [desc.path] });
      showToast(t("«{name}» enviado a la Papelera", { name: desc.name }), "ok");
      const sibs = state.viewerSiblings;
      const idx = sibs.items.findIndex((it) => it.path.toLowerCase() === desc.path.toLowerCase());
      if (idx >= 0) sibs.items.splice(idx, 1);
      if (sibs.items.length > 0) {
        const nextIdx = Math.min(idx >= 0 ? idx : sibs.index, sibs.items.length - 1);
        sibs.index = nextIdx;
        await openInViewer(sibs.items[nextIdx].path);
      } else {
        const imgEl = $("viewer-img");
        const vidEl = $("viewer-video");
        const audEl = $("viewer-audio");
        vidEl.pause();
        vidEl.removeAttribute("src");
        audEl.pause();
        audEl.removeAttribute("src");
        stopAudioRaf();
        imgEl.hidden = true;
        vidEl.hidden = true;
        $("viewer-audio-wrap").hidden = true;
        $("viewer-grid").hidden = true;
        state.viewerDesc = null;
        $("viewer-path").textContent = "";
        $("viewer-info").textContent = t("Carpeta sin más archivos de este tipo");
        updateTopbar();
        updateViewerToolbar();
        renderViewerQueue();
      }
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  // ----- Visor de fotos nivel Zeiger (zoom hacia cursor 128×, rejilla >=12×, pan, cuentagotas C, rotar R) -----
  function resetPhotoTransform(fillViewport = false) {
    const imgEl = $("viewer-img");
    const stage = $("viewer-stage");
    const p = state.viewerPhoto;
    const nw = imgEl.naturalWidth;
    const nh = imgEl.naturalHeight;
    if (!nw || !nh) return;
    const rect = stage.getBoundingClientRect();
    // Al recortar queda un margen para agarrar los tiradores del borde
    const margin = p.cropping ? 56 : 0;
    const sw = Math.max(rect.width - margin, 1);
    const sh = Math.max(rect.height - margin, 1);
    const frame = photoFrame();
    const rw = p.rot % 180 === 0 ? frame.width : frame.height;
    const rh = p.rot % 180 === 0 ? frame.height : frame.width;
    const rawFit = Math.min(sw / rw, sh / rh);
    p.scale = clamp(fillViewport ? rawFit : Math.min(1, rawFit), 0.02, 128);
    p.panX = 0;
    p.panY = 0;
    if (p.crop && !p.cropping) {
      const box = imageRectToStage(frame);
      p.panX = rect.width / 2 - (box.left + box.right) / 2;
      p.panY = rect.height / 2 - (box.top + box.bottom) / 2;
    }
    p.fitMode = true;
    applyPhotoTransform();
  }

  // Zona visible de la foto en píxeles originales: el recorte aplicado o la imagen entera.
  function photoFrame() {
    const p = state.viewerPhoto;
    const img = $("viewer-img");
    return p.crop && !p.cropping ? p.crop : { x: 0, y: 0, width: img.naturalWidth, height: img.naturalHeight };
  }

  // Píxel original -> punto del escenario. Mismo orden que el motor: espejo y después giro.
  function imageToStage(x, y) {
    const img = $("viewer-img");
    const p = state.viewerPhoto;
    const rect = $("viewer-stage").getBoundingClientRect();
    const dx = (x - img.naturalWidth / 2) * (p.flipH ? -1 : 1);
    const dy = y - img.naturalHeight / 2;
    let rx, ry;
    if (p.rot === 90) { rx = -dy; ry = dx; }
    else if (p.rot === 180) { rx = -dx; ry = -dy; }
    else if (p.rot === 270) { rx = dy; ry = -dx; }
    else { rx = dx; ry = dy; }
    return { x: rect.width / 2 + p.panX + rx * p.scale, y: rect.height / 2 + p.panY + ry * p.scale };
  }

  function stageToImage(sx, sy) {
    const img = $("viewer-img");
    const p = state.viewerPhoto;
    const rect = $("viewer-stage").getBoundingClientRect();
    const rx = (sx - rect.width / 2 - p.panX) / p.scale;
    const ry = (sy - rect.height / 2 - p.panY) / p.scale;
    let dx, dy;
    if (p.rot === 90) { dx = ry; dy = -rx; }
    else if (p.rot === 180) { dx = -rx; dy = -ry; }
    else if (p.rot === 270) { dx = -ry; dy = rx; }
    else { dx = rx; dy = ry; }
    return { x: (p.flipH ? -dx : dx) + img.naturalWidth / 2, y: dy + img.naturalHeight / 2 };
  }

  function imageRectToStage(r) {
    const a = imageToStage(r.x, r.y);
    const b = imageToStage(r.x + r.width, r.y + r.height);
    return {
      left: Math.min(a.x, b.x),
      top: Math.min(a.y, b.y),
      right: Math.max(a.x, b.x),
      bottom: Math.max(a.y, b.y),
    };
  }

  function applyPhotoTransform() {
    const imgEl = $("viewer-img");
    const stage = $("viewer-stage");
    const p = state.viewerPhoto;
    const nw = imgEl.naturalWidth;
    const nh = imgEl.naturalHeight;
    if (!nw || !nh || imgEl.hidden) return;
    imgEl.classList.add("transformed");
    imgEl.classList.toggle("pixelated", p.scale >= 12);
    imgEl.style.width = `${nw}px`;
    imgEl.style.height = `${nh}px`;
    imgEl.style.transform = `translate(calc(-50% + ${p.panX}px), calc(-50% + ${p.panY}px)) scale(${p.scale}) rotate(${p.rot}deg)${p.flipH ? " scaleX(-1)" : ""}`;
    const frame = photoFrame();
    imgEl.style.clipPath = p.crop && !p.cropping
      ? `inset(${frame.y}px ${nw - frame.x - frame.width}px ${nh - frame.y - frame.height}px ${frame.x}px)`
      : "";

    stage.classList.toggle("cropping", p.cropping);
    stage.classList.toggle("eyedropper-active", p.eyedropper);
    stage.classList.toggle("panning", p.panning);
    stage.classList.toggle("pan-ready", !p.eyedropper && !p.panning && !p.cropping);

    $("vt-zoom-label").textContent = `${Math.round(p.scale * 100)}%`;
    if (state.viewerDesc) {
      const [w, h] = p.rot % 180 ? [frame.height, frame.width] : [frame.width, frame.height];
      $("viewer-info").textContent = `${w}×${h} · ${formatBytes(state.viewerDesc.size)}`;
    }
    drawPixelGrid();
    positionCropBox();
  }

  function zoomPhotoAt(newScale, clientX = null, clientY = null) {
    const stage = $("viewer-stage");
    const p = state.viewerPhoto;
    const next = clamp(newScale, 0.02, 128);
    const rect = stage.getBoundingClientRect();
    const cx = rect.width / 2;
    const cy = rect.height / 2;
    const mx = clientX == null ? cx : clientX - rect.left;
    const my = clientY == null ? cy : clientY - rect.top;
    const ratio = next / (p.scale || 1);
    p.panX = mx - cx - (mx - cx - p.panX) * ratio;
    p.panY = my - cy - (my - cy - p.panY) * ratio;
    p.scale = next;
    p.fitMode = false;
    applyPhotoTransform();
  }

  function screenToImagePixel(clientX, clientY) {
    const imgEl = $("viewer-img");
    const stage = $("viewer-stage");
    if (!imgEl.naturalWidth || !imgEl.naturalHeight || imgEl.hidden) return null;
    const rect = stage.getBoundingClientRect();
    const hit = stageToImage(clientX - rect.left, clientY - rect.top);
    const px = Math.floor(hit.x);
    const py = Math.floor(hit.y);
    const f = photoFrame();
    if (px < f.x || py < f.y || px >= f.x + f.width || py >= f.y + f.height) return null;
    return { px, py };
  }

  function drawPixelGrid() {
    const canvas = $("viewer-grid");
    const imgEl = $("viewer-img");
    const stage = $("viewer-stage");
    const p = state.viewerPhoto;
    if (state.viewerDesc?.kind !== "image" || imgEl.hidden || p.scale < 12) {
      canvas.hidden = true;
      return;
    }
    const nw = imgEl.naturalWidth;
    const nh = imgEl.naturalHeight;
    if (!nw || !nh) { canvas.hidden = true; return; }
    canvas.hidden = false;
    const rect = stage.getBoundingClientRect();
    const dpr = window.devicePixelRatio || 1;
    const cw = Math.max(1, Math.round(rect.width * dpr));
    const ch = Math.max(1, Math.round(rect.height * dpr));
    if (canvas.width !== cw || canvas.height !== ch) {
      canvas.width = cw;
      canvas.height = ch;
    }
    const ctx = canvas.getContext("2d");
    ctx.clearRect(0, 0, cw, ch);

    const { left, top, right, bottom } = imageRectToStage(photoFrame());
    const rw = Math.round((right - left) / p.scale);
    const rh = Math.round((bottom - top) / p.scale);

    const cStart = Math.max(0, Math.ceil((0 - left) / p.scale));
    const cEnd = Math.min(rw, Math.floor((rect.width - left) / p.scale));
    const rStart = Math.max(0, Math.ceil((0 - top) / p.scale));
    const rEnd = Math.min(rh, Math.floor((rect.height - top) / p.scale));

    const y0 = Math.max(0, Math.round(top * dpr));
    const y1 = Math.min(ch, Math.round(bottom * dpr));
    const x0 = Math.max(0, Math.round(left * dpr));
    const x1 = Math.min(cw, Math.round(right * dpr));

    ctx.lineWidth = 1;
    ctx.strokeStyle = "rgba(130, 130, 136, 0.34)";
    ctx.beginPath();
    for (let c = cStart; c <= cEnd; c++) {
      const gx = Math.round((left + c * p.scale) * dpr) + 0.5;
      ctx.moveTo(gx, y0);
      ctx.lineTo(gx, y1);
    }
    for (let r = rStart; r <= rEnd; r++) {
      const gy = Math.round((top + r * p.scale) * dpr) + 0.5;
      ctx.moveTo(x0, gy);
      ctx.lineTo(x1, gy);
    }
    ctx.stroke();

    if (p.eyedropper && p.hoverPixel) {
      const { px, py } = p.hoverPixel;
      const cell = imageRectToStage({ x: px, y: py, width: 1, height: 1 });
      const hx = Math.round(cell.left * dpr) + 0.5;
      const hy = Math.round(cell.top * dpr) + 0.5;
      const hs = Math.round(p.scale * dpr);
      ctx.strokeStyle = "#f2f2ef";
      ctx.lineWidth = Math.max(1.5, dpr);
      ctx.strokeRect(hx, hy, hs, hs);
    }
  }

  function ensurePhotoOffscreen() {
    const imgEl = $("viewer-img");
    const p = state.viewerPhoto;
    if (!imgEl.naturalWidth || !imgEl.naturalHeight) return null;
    if (p.offscreen && p.offscreenSrc === imgEl.src) return p.offscreenCtx;
    const c = document.createElement("canvas");
    c.width = imgEl.naturalWidth;
    c.height = imgEl.naturalHeight;
    const ctx = c.getContext("2d", { willReadFrequently: true });
    ctx.drawImage(imgEl, 0, 0, c.width, c.height);
    p.offscreen = c;
    p.offscreenCtx = ctx;
    p.offscreenSrc = imgEl.src;
    return ctx;
  }

  function samplePhotoPixel(px, py) {
    try {
      const ctx = ensurePhotoOffscreen();
      if (!ctx) return null;
      const data = ctx.getImageData(px, py, 1, 1).data;
      const toHex = (n) => n.toString(16).padStart(2, "0").toUpperCase();
      const hex = `#${toHex(data[0])}${toHex(data[1])}${toHex(data[2])}`;
      state.viewerPhoto.lastColor = hex;
      const sw = $("vt-color-swatch");
      sw.style.background = hex;
      sw.hidden = false;
      $("vt-color-label").textContent = hex;
      return { hex, r: data[0], g: data[1], b: data[2], px, py };
    } catch (_) {
      return null;
    }
  }

  async function pickAndCopyColorAt(clientX, clientY) {
    const hit = screenToImagePixel(clientX, clientY);
    if (!hit) return null;
    const res = samplePhotoPixel(hit.px, hit.py);
    if (!res) return null;
    await copyPlainText(res.hex);
    showViewerHud(t("{hex} · ({x}, {y}) copiado", { hex: res.hex, x: res.px, y: res.py }));
    showToast(t("Color {hex} copiado al portapapeles", { hex: res.hex }), "ok");
    return res;
  }

  async function toggleEyedropper(fromKey = false) {
    const p = state.viewerPhoto;
    if (state.viewerDesc?.kind !== "image" || p.cropping) return;
    p.eyedropper = !p.eyedropper;
    updateViewerToolbar();
    applyPhotoTransform();
    if (p.eyedropper && fromKey && p.lastMouseX != null && p.lastMouseY != null) {
      await pickAndCopyColorAt(p.lastMouseX, p.lastMouseY);
    } else if (p.eyedropper) {
      showViewerHud(t("Cuentagotas activo · clic para copiar #RRGGBB"));
    } else {
      p.hoverPixel = null;
      drawPixelGrid();
    }
  }

  function rotatePhotoView() {
    if (state.viewerDesc?.kind !== "image") return;
    state.viewerPhoto.rot = (state.viewerPhoto.rot + 90) % 360;
    resetPhotoTransform(false);
    updateViewerToolbar();
    showViewerHud(t("Rotación {n}°", { n: state.viewerPhoto.rot }));
  }

  function togglePhotoEdit(force = null) {
    state.viewerPhoto.editing = force == null ? !state.viewerPhoto.editing : !!force;
    updateViewerToolbar();
  }

  // Espejo horizontal de lo que se ve. Con la foto girada 90° equivale a espejo más giro inverso.
  function flipPhotoView() {
    if (state.viewerDesc?.kind !== "image") return;
    const p = state.viewerPhoto;
    p.flipH = !p.flipH;
    if (p.rot % 180) p.rot = 360 - p.rot;
    p.panX = -p.panX;
    applyPhotoTransform();
    updateViewerToolbar();
    showViewerHud(t(p.flipH ? "Espejo activado" : "Espejo desactivado"));
  }

  // ----- Recorte -----
  function isFullPhoto(r) {
    const img = $("viewer-img");
    return r.width === img.naturalWidth && r.height === img.naturalHeight;
  }

  function showCropSize() {
    const { cropDraft: r, rot } = state.viewerPhoto;
    const [w, h] = rot % 180 ? [r.height, r.width] : [r.width, r.height];
    showViewerHud(`${w} × ${h} px`, true);
  }

  function positionCropBox() {
    const p = state.viewerPhoto;
    if (!p.cropping) return;
    const box = $("viewer-crop");
    const r = imageRectToStage(p.cropDraft);
    box.style.left = `${r.left}px`;
    box.style.top = `${r.top}px`;
    box.style.width = `${r.right - r.left}px`;
    box.style.height = `${r.bottom - r.top}px`;
    box.classList.toggle("full", isFullPhoto(p.cropDraft));
    showCropSize();
  }

  function startCrop() {
    const img = $("viewer-img");
    const p = state.viewerPhoto;
    if (state.viewerDesc?.kind !== "image" || p.cropping || !img.naturalWidth) return;
    p.eyedropper = false;
    p.hoverPixel = null;
    p.cropping = true;
    p.cropDraft = p.crop || { x: 0, y: 0, width: img.naturalWidth, height: img.naturalHeight };
    $("viewer-crop").hidden = false;
    $("viewer-crop-bar").hidden = false;
    resetPhotoTransform(false);
    updateViewerToolbar();
  }

  function finishCrop(apply) {
    const p = state.viewerPhoto;
    if (!p.cropping) return;
    p.crop = apply && !isFullPhoto(p.cropDraft) ? p.cropDraft : null;
    closeCropUi();
    resetPhotoTransform(false);
    updateViewerToolbar();
  }

  function closeCropUi() {
    const p = state.viewerPhoto;
    p.cropping = false;
    p.cropDraft = null;
    p.cropDrag = null;
    $("viewer-crop").hidden = true;
    $("viewer-crop-bar").hidden = true;
    $("viewer-stage").classList.remove("cropping");
    hideViewerHud();
  }

  function beginCropDrag(e) {
    const p = state.viewerPhoto;
    const stage = $("viewer-stage");
    const rect = stage.getBoundingClientRect();
    const handle = e.target.dataset?.cropHandle;
    const inside = e.target.id === "viewer-crop" && !isFullPhoto(p.cropDraft);
    p.cropDrag = {
      mode: handle ? "resize" : inside ? "move" : "draw",
      handle: handle || "",
      startX: e.clientX - rect.left,
      startY: e.clientY - rect.top,
      origin: p.cropDraft,
      view: imageRectToStage(p.cropDraft),
    };
    stage.setPointerCapture(e.pointerId);
  }

  function moveCropDrag(e) {
    const p = state.viewerPhoto;
    const d = p.cropDrag;
    if (!d) return;
    const img = $("viewer-img");
    const nw = img.naturalWidth;
    const nh = img.naturalHeight;
    const rect = $("viewer-stage").getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;

    if (d.mode === "move") {
      const from = stageToImage(d.startX, d.startY);
      const to = stageToImage(x, y);
      const o = d.origin;
      p.cropDraft = {
        ...o,
        x: clamp(Math.round(o.x + to.x - from.x), 0, nw - o.width),
        y: clamp(Math.round(o.y + to.y - from.y), 0, nh - o.height),
      };
    } else {
      let { left, top, right, bottom } = d.view;
      if (d.mode === "draw") {
        if (Math.hypot(x - d.startX, y - d.startY) < 4) return;
        [left, top, right, bottom] = [d.startX, d.startY, x, y];
      } else {
        if (d.handle.includes("w")) left = x;
        if (d.handle.includes("e")) right = x;
        if (d.handle.includes("n")) top = y;
        if (d.handle.includes("s")) bottom = y;
      }
      const a = stageToImage(left, top);
      const b = stageToImage(right, bottom);
      const x0 = clamp(Math.round(Math.min(a.x, b.x)), 0, nw - 1);
      const y0 = clamp(Math.round(Math.min(a.y, b.y)), 0, nh - 1);
      p.cropDraft = {
        x: x0,
        y: y0,
        width: clamp(Math.round(Math.max(a.x, b.x)), x0 + 1, nw) - x0,
        height: clamp(Math.round(Math.max(a.y, b.y)), y0 + 1, nh) - y0,
      };
    }
    positionCropBox();
  }

  async function savePhotoCopy() {
    const desc = state.viewerDesc;
    const p = state.viewerPhoto;
    const btn = $("vt-photo-save");
    if (desc?.kind !== "image" || !invoke || btn.disabled) return null;
    const reqId = state.viewerReqId;
    const area = p.cropping ? p.cropDraft : p.crop;
    const edit = photoEditKey();
    btn.disabled = true;
    try {
      const res = await invoke("transform_image_cmd", {
        path: desc.path,
        target: null,
        quality: 92,
        maxSide: 0,
        background: "#ffffff",
        rotate: p.rot,
        flipH: p.flipH,
        flipV: false,
        crop: area && !isFullPhoto(area) ? area : null,
        outputDir: null,
        overwrite: false,
      });
      if (!res.ok) throw res.error || t("No se pudo guardar la copia.");
      showToast(t("Copia guardada: {path}", { path: res.output }), "ok");
      if (state.viewerReqId === reqId) {
        p.savedEdit = edit;
        updateViewerToolbar();
        state.viewerSiblings = { kind: null, index: 0, items: [] };
        loadViewerSiblings(desc, reqId);
      }
      return res;
    } catch (err) {
      showToast(String(err), "err");
      return null;
    } finally {
      btn.disabled = false;
    }
  }

  // ----- Reproductor de audio nativo estilo Untitled -----
  function generateFallbackWaveform(seedStr, barCount = 320) {
    let h = 2166136261 >>> 0;
    for (let i = 0; i < seedStr.length; i++) {
      h ^= seedStr.charCodeAt(i);
      h = Math.imul(h, 16777619) >>> 0;
    }
    const nextRand = () => {
      h = (h + 0x6D2B79F5) >>> 0;
      let t = Math.imul(h ^ (h >>> 15), 1 | h);
      t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
    const raw = new Float32Array(barCount);
    for (let i = 0; i < barCount; i++) {
      const pos = i / barCount;
      const env = Math.sin(Math.min(1, pos * 10) * Math.PI * 0.5)
        * Math.sin(Math.min(1, (1 - pos) * 10) * Math.PI * 0.5);
      const wave = 0.45 + 0.35 * Math.sin(pos * Math.PI * 7 + (h % 7)) * Math.cos(pos * Math.PI * 19);
      raw[i] = clamp((0.18 + 0.72 * nextRand() * (0.65 + 0.35 * wave)) * (0.35 + 0.65 * env), 0.08, 0.96);
    }
    const smooth = new Array(barCount);
    for (let i = 0; i < barCount; i++) {
      const a = raw[Math.max(0, i - 1)];
      const b = raw[i];
      const c = raw[Math.min(barCount - 1, i + 1)];
      smooth[i] = a * 0.22 + b * 0.56 + c * 0.22;
    }
    return smooth;
  }

  async function decodeRealWaveform(desc, reqId) {
    const a = state.viewerAudio;
    if (a.decodeAbort) {
      a.decodeAbort.abort();
      a.decodeAbort = null;
    }
    a.peaks = generateFallbackWaveform(`${desc.name}|${desc.size}`, 320);
    a.peaksReal = false;
    a.waveStatus = () => (desc.size > 25 * 1024 * 1024 ? t("Onda estimada (>25 MB)") : "");
    $("audio-wave-status").textContent = a.waveStatus();
    drawAudioWaveform();

    if (!desc.media_url || desc.size > 25 * 1024 * 1024) return;
    const ctrl = new AbortController();
    a.decodeAbort = ctrl;
    try {
      const resp = await fetch(desc.media_url, { signal: ctrl.signal });
      if (!resp.ok) return;
      const buf = await resp.arrayBuffer();
      if (state.viewerReqId !== reqId || ctrl.signal.aborted) return;
      if (buf.byteLength === 0 || buf.byteLength > 25 * 1024 * 1024) return;

      const AudioCtx = window.AudioContext || window.webkitAudioContext;
      if (!AudioCtx) return;
      if (!a.decodeCtx) a.decodeCtx = new AudioCtx();
      const decoded = await a.decodeCtx.decodeAudioData(buf.slice(0));
      if (state.viewerReqId !== reqId || ctrl.signal.aborted) return;

      const channels = decoded.numberOfChannels;
      const len = decoded.length;
      if (!channels || !len) return;
      const barCount = clamp(Math.round(decoded.duration * 12), 180, 640);
      const block = Math.max(1, Math.floor(len / barCount));
      const ch0 = decoded.getChannelData(0);
      const ch1 = channels > 1 ? decoded.getChannelData(1) : null;
      const stride = Math.max(1, Math.floor(block / 64));
      const peaks = new Array(barCount);
      let maxVal = 0.001;
      for (let i = 0; i < barCount; i++) {
        const start = i * block;
        const end = Math.min(len, start + block);
        let peak = 0;
        for (let s = start; s < end; s += stride) {
          let v = Math.abs(ch0[s]);
          if (ch1) v = Math.max(v, Math.abs(ch1[s]));
          if (v > peak) peak = v;
        }
        peaks[i] = peak;
        if (peak > maxVal) maxVal = peak;
      }
      for (let i = 0; i < barCount; i++) {
        peaks[i] = clamp((peaks[i] / maxVal) * 0.94, 0.06, 0.98);
      }
      a.peaks = peaks;
      a.peaksReal = true;
      a.waveStatus = () => `${decoded.sampleRate / 1000} kHz · ${channels === 1 ? "Mono" : t("Estéreo")}`;
      $("audio-wave-status").textContent = a.waveStatus();
      drawAudioWaveform();
    } catch (_) {
      // Fallback determinista ya está dibujado.
    }
  }

  function audioTapeMetrics() {
    const a = state.viewerAudio;
    const barStep = 4;
    const totalW = Math.max(1, a.peaks.length * barStep);
    return { barStep, totalW };
  }

  function drawAudioWaveform() {
    const wrap = $("viewer-audio-wrap");
    const canvas = $("audio-waveform");
    if (!wrap || wrap.hidden || !canvas) return;
    const rect = canvas.getBoundingClientRect();
    if (rect.width < 4 || rect.height < 4) return;
    const dpr = window.devicePixelRatio || 1;
    const cw = Math.round(rect.width * dpr);
    const ch = Math.round(rect.height * dpr);
    if (canvas.width !== cw || canvas.height !== ch) {
      canvas.width = cw;
      canvas.height = ch;
    }
    const ctx = canvas.getContext("2d");
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const w = rect.width;
    const h = rect.height;
    ctx.clearRect(0, 0, w, h);

    const styles = getComputedStyle(document.documentElement);
    const colPlayed = styles.getPropertyValue("--paper").trim() || "#f2f2ef";
    const colRest = styles.getPropertyValue("--line-3").trim() || "#4a4a4f";
    const colLine = styles.getPropertyValue("--line").trim() || "#222225";

    const midX = w / 2;
    const midY = h / 2;
    ctx.fillStyle = colLine;
    ctx.fillRect(0, Math.round(midY), w, 1);

    const aud = $("viewer-audio");
    const dur = Number.isFinite(aud.duration) && aud.duration > 0 ? aud.duration : 0;
    const cur = aud.currentTime || 0;
    const progress = dur > 0 ? clamp(cur / dur, 0, 1) : 0;

    const peaks = state.viewerAudio.peaks;
    const { barStep, totalW } = audioTapeMetrics();
    const barW = 2;
    const tapeStart = midX - progress * totalW;
    const maxBarH = h - 18;

    const first = Math.max(0, Math.floor((-tapeStart - barStep) / barStep));
    const last = Math.min(peaks.length - 1, Math.ceil((w - tapeStart + barStep) / barStep));

    for (let i = first; i <= last; i++) {
      const x = tapeStart + i * barStep;
      const amp = peaks[i] || 0.1;
      const bh = Math.max(3, amp * maxBarH);
      ctx.fillStyle = x <= midX ? colPlayed : colRest;
      ctx.fillRect(Math.round(x), Math.round(midY - bh / 2), barW, Math.round(bh));
    }
  }

  function updateAudioTrackMeta() {
    const desc = state.viewerDesc;
    if (!desc || desc.kind !== "audio") return;
    const stem = desc.name.replace(/\.[^.]+$/, "");
    const folder = desc.path.split(/[\\/]/).slice(-2, -1)[0] || "";
    const sibs = state.viewerSiblings;
    const idxTxt = sibs.items.length > 1 ? ` · ${sibs.index + 1}/${sibs.items.length}` : "";
    $("audio-track-title").textContent = stem || desc.name;
    $("audio-track-sub").textContent = `${(desc.ext || "AUDIO").toUpperCase()} · ${formatBytes(desc.size)}${folder ? ` · ${folder}` : ""}${idxTxt}`;
    $("audio-vinyl-fmt").textContent = (desc.ext || "AUDIO").toUpperCase();
  }

  function updateAudioUi() {
    const aud = $("viewer-audio");
    const playing = !aud.paused && !aud.ended;
    const dur = Number.isFinite(aud.duration) && aud.duration > 0 ? aud.duration : 0;
    const cur = aud.currentTime || 0;
    const progress = dur > 0 ? clamp(cur / dur, 0, 1) : 0;

    // Rotación acoplada directamente a audio.currentTime (33 1/3 RPM = 200°/s), sombra fija
    const deg = (cur * 200) % 360;
    $("audio-vinyl").style.transform = `rotate(${deg.toFixed(2)}deg)`;

    const arm = $("audio-tonearm");
    arm.classList.toggle("playing", playing);
    arm.style.transform = playing
      ? `rotate(${(2 + progress * 12).toFixed(2)}deg)`
      : "rotate(-22deg)";

    $("audio-ico-play").hidden = playing;
    $("audio-ico-pause").hidden = !playing;
    $("audio-time-cur").textContent = formatClock(cur);
    $("audio-time-dur").textContent = dur > 0 ? formatClock(dur) : "00:00";

    const sp = state.viewerAudio.speeds[state.viewerAudio.speedIdx];
    $("audio-speed-btn").textContent = `${decimal(sp)}×`;
    $("audio-shuffle-btn").setAttribute("aria-pressed", state.viewerAudio.shuffle ? "true" : "false");
    $("audio-repeat-btn").setAttribute("aria-pressed", state.viewerAudio.repeat !== "off" ? "true" : "false");
    $("audio-repeat-one").hidden = state.viewerAudio.repeat !== "one";

    drawAudioWaveform();
    updateMediaSessionPosition(aud);
  }

  function startAudioRaf() {
    if (state.viewerAudio.rafId) return;
    const tick = () => {
      state.viewerAudio.rafId = 0;
      const aud = $("viewer-audio");
      if (state.view !== "viewer" || state.viewerDesc?.kind !== "audio") return;
      updateAudioUi();
      if (!aud.paused && !aud.ended) {
        state.viewerAudio.rafId = requestAnimationFrame(tick);
      }
    };
    state.viewerAudio.rafId = requestAnimationFrame(tick);
  }

  function setupMediaSession(desc, mediaEl) {
    if (!("mediaSession" in navigator) || !desc) return;
    try {
      const stem = desc.name.replace(/\.[^.]+$/, "");
      const folder = desc.path.split(/[\\/]/).slice(-2, -1)[0] || "Navaja";
      navigator.mediaSession.metadata = new MediaMetadata({
        title: stem || desc.name,
        artist: folder,
        album: (desc.ext || desc.kind || "Navaja").toUpperCase(),
      });
      const safe = (action, fn) => {
        try { navigator.mediaSession.setActionHandler(action, fn); } catch (_) {}
      };
      safe("play", () => mediaEl.play().catch(() => {}));
      safe("pause", () => mediaEl.pause());
      safe("stop", () => { mediaEl.pause(); mediaEl.currentTime = 0; });
      safe("previoustrack", () => navigateViewerSibling(-1, { wrap: true }));
      safe("nexttrack", () => navigateViewerSibling(1, { wrap: true }));
      safe("seekbackward", (d) => {
        mediaEl.currentTime = Math.max(0, (mediaEl.currentTime || 0) - (d?.seekOffset || 5));
      });
      safe("seekforward", (d) => {
        const dur = Number.isFinite(mediaEl.duration) ? mediaEl.duration : Infinity;
        mediaEl.currentTime = Math.min(dur, (mediaEl.currentTime || 0) + (d?.seekOffset || 5));
      });
      safe("seekto", (d) => {
        if (d && Number.isFinite(d.seekTime)) {
          mediaEl.currentTime = clamp(d.seekTime, 0, mediaEl.duration || Infinity);
        }
      });
      navigator.mediaSession.playbackState = mediaEl.paused ? "paused" : "playing";
    } catch (_) {}
  }

  function updateMediaSessionPosition(mediaEl) {
    if (!("mediaSession" in navigator)) return;
    try {
      navigator.mediaSession.playbackState = mediaEl.paused ? "paused" : "playing";
      if (
        typeof navigator.mediaSession.setPositionState === "function"
        && Number.isFinite(mediaEl.duration)
        && mediaEl.duration > 0
      ) {
        navigator.mediaSession.setPositionState({
          duration: mediaEl.duration,
          playbackRate: mediaEl.playbackRate || 1,
          position: clamp(mediaEl.currentTime || 0, 0, mediaEl.duration),
        });
      }
    } catch (_) {}
  }

  function stepVideoFrame(dir) {
    const vidEl = $("viewer-video");
    if (state.viewerDesc?.kind !== "video" || vidEl.hidden) return;
    vidEl.pause();
    const fps = state.viewerPlan?.fps > 1 ? state.viewerPlan.fps : 30;
    const step = 1 / fps;
    const dur = Number.isFinite(vidEl.duration) ? vidEl.duration : Infinity;
    vidEl.currentTime = clamp((vidEl.currentTime || 0) + dir * step, 0, dur);
    showViewerHud(t("{d} fotograma · {time}", { d: dir > 0 ? "+1" : "−1", time: formatClock(vidEl.currentTime) }));
  }

  // ----- Lector de PDF integrado 100 % Rust puro (hayro) -----
  function pdfPageUrl(page, scale) {
    const base = state.viewerPdf.baseUrl;
    if (!base) return "";
    const s = clamp(scale, 0.2, 5.0).toFixed(2);
    return `${base}?page=${page}&scale=${s}`;
  }

  function applyPdfDisplaySize() {
    const pdf = state.viewerPdf;
    const img = $("viewer-pdf-img");
    const wrap = $("pdf-canvas-wrap");
    if (!pdf.baseW || !pdf.baseH || !img) return;
    if (pdf.fitMode && wrap) {
      const availW = Math.max(wrap.clientWidth - 52, 240);
      const availH = Math.max(wrap.clientHeight - 44, 240);
      pdf.scale = clamp(Math.min(availW / pdf.baseW, availH / pdf.baseH), 0.25, 4.0);
    }
    img.style.width = `${Math.round(pdf.baseW * pdf.scale)}px`;
    img.style.height = `${Math.round(pdf.baseH * pdf.scale)}px`;
    positionSignBox();
    updateViewerToolbar();
  }

  function schedulePdfSharpRerender() {
    const pdf = state.viewerPdf;
    clearTimeout(pdf.renderTimer);
    const dpr = window.devicePixelRatio || 1;
    const desired = clamp(pdf.scale * dpr, 0.35, 5.0);
    if (pdf.renderedScale > 0 && Math.abs(desired - pdf.renderedScale) / pdf.renderedScale < 0.14) {
      return;
    }
    const reqId = state.viewerReqId;
    const page = pdf.page;
    pdf.renderTimer = setTimeout(() => {
      if (state.viewerReqId !== reqId || state.viewerDesc?.kind !== "pdf" || state.viewerPdf.page !== page) return;
      renderPdfPage(page, { keepFit: state.viewerPdf.fitMode, silent: true });
    }, 150);
  }

  async function renderPdfPage(page, opts = {}) {
    const pdf = state.viewerPdf;
    const desc = state.viewerDesc;
    if (!desc || desc.kind !== "pdf" || !pdf.baseUrl) return;
    const reqId = state.viewerReqId;
    const targetPage = clamp(Math.floor(Number(page) || 1), 1, Math.max(1, pdf.pageCount));
    pdf.page = targetPage;
    if (!opts.keepFit && opts.fitMode != null) pdf.fitMode = !!opts.fitMode;

    const dpr = window.devicePixelRatio || 1;
    const renderScale = clamp((pdf.fitMode ? Math.max(pdf.scale, 1.35) : pdf.scale) * dpr, 0.4, 5.0);
    const url = pdfPageUrl(targetPage, renderScale);
    const img = $("viewer-pdf-img");

    updateTopbar();
    updateViewerToolbar();
    highlightActivePdfThumb();

    img.src = url;
    try {
      await img.decode();
    } catch (_) {
      await new Promise((resolve) => {
        if (img.complete) return resolve();
        img.addEventListener("load", resolve, { once: true });
        img.addEventListener("error", resolve, { once: true });
      });
    }
    if (state.viewerReqId !== reqId) return;
    if (img.naturalWidth > 0 && img.naturalHeight > 0) {
      pdf.renderedScale = renderScale;
      pdf.baseW = img.naturalWidth / renderScale;
      pdf.baseH = img.naturalHeight / renderScale;
      applyPdfDisplaySize();
      state.viewerFrameVerified = true;
      if (!opts.silent && !state.viewerFirstMarkSent) {
        state.viewerFirstMarkSent = true;
        await painted();
        if (state.viewerReqId === reqId) {
          await markTiming("se ve " + desc.name);
        }
      }
      // Precargar página siguiente y anterior en caché LRU del servidor local
      for (const nextP of [targetPage + 1, targetPage - 1]) {
        if (nextP >= 1 && nextP <= pdf.pageCount) {
          const pre = new Image();
          pre.decoding = "async";
          pre.src = pdfPageUrl(nextP, renderScale);
        }
      }
    }
  }

  function setPdfZoom(nextScale, clientX = null, clientY = null) {
    const pdf = state.viewerPdf;
    if (state.viewerDesc?.kind !== "pdf") return;
    const wrap = $("pdf-canvas-wrap");
    const prevScale = pdf.scale || 1;
    const clamped = clamp(nextScale, 0.25, 4.5);
    const ratio = clamped / prevScale;

    let relX = 0.5;
    let relY = 0.5;
    let cx = 0;
    let cy = 0;
    if (wrap && clientX != null && clientY != null) {
      const rect = wrap.getBoundingClientRect();
      cx = clientX - rect.left;
      cy = clientY - rect.top;
      relX = (wrap.scrollLeft + cx) / Math.max(wrap.scrollWidth, 1);
      relY = (wrap.scrollTop + cy) / Math.max(wrap.scrollHeight, 1);
    }

    pdf.fitMode = false;
    pdf.scale = clamped;
    applyPdfDisplaySize();

    if (wrap && clientX != null && clientY != null) {
      wrap.scrollLeft = Math.max(0, relX * wrap.scrollWidth - cx);
      wrap.scrollTop = Math.max(0, relY * wrap.scrollHeight - cy);
    } else if (wrap && Number.isFinite(ratio)) {
      wrap.scrollLeft = Math.max(0, wrap.scrollLeft * ratio);
      wrap.scrollTop = Math.max(0, wrap.scrollTop * ratio);
    }
    schedulePdfSharpRerender();
  }

  function togglePdfTheme() {
    if (state.viewerDesc?.kind !== "pdf") return;
    state.viewerPdf.darkPaper = !state.viewerPdf.darkPaper;
    $("viewer-pdf-wrap").classList.toggle("pdf-dark", state.viewerPdf.darkPaper);
    updateViewerToolbar();
    showViewerHud(state.viewerPdf.darkPaper ? t("PDF: oscuro invertido") : t("PDF: papel claro"));
  }

  function highlightActivePdfThumb() {
    const list = $("pdf-thumbs-list");
    if (!list) return;
    const cur = state.viewerPdf.page;
    list.querySelectorAll(".pdf-thumb-item").forEach((el) => {
      const active = Number(el.dataset.pdfThumb) === cur;
      el.classList.toggle("active", active);
      if (active && state.viewerPdf.thumbsOpen) {
        el.scrollIntoView({ block: "nearest" });
      }
    });
  }

  function renderPdfThumbs() {
    const pdf = state.viewerPdf;
    const drawer = $("pdf-thumbs-drawer");
    const list = $("pdf-thumbs-list");
    drawer.hidden = !pdf.thumbsOpen;
    $("pdf-thumbs-count").textContent = String(pdf.pageCount);
    if (!pdf.thumbsOpen || !pdf.baseUrl) return;
    if (pdf.thumbsRenderedPath === pdf.path && list.children.length === pdf.pageCount) {
      highlightActivePdfThumb();
      return;
    }
    pdf.thumbsRenderedPath = pdf.path;
    let html = "";
    for (let i = 1; i <= pdf.pageCount; i++) {
      const act = i === pdf.page ? " active" : "";
      const thumbUrl = pdfPageUrl(i, 0.32);
      html += `
        <button class="pdf-thumb-item${act}" data-pdf-thumb="${i}" type="button" title="${t("Ir a página {n}", { n: i })}">
          <img class="pdf-thumb-img" loading="lazy" decoding="async" src="${escapeHtml(thumbUrl)}" alt="${t("Página {n}", { n: i })}" />
          <span class="pdf-thumb-num mono">${i}</span>
        </button>`;
    }
    list.innerHTML = html;
  }

  function togglePdfThumbs(force = null) {
    if (state.viewerDesc?.kind !== "pdf") return;
    state.viewerPdf.thumbsOpen = force == null ? !state.viewerPdf.thumbsOpen : !!force;
    updateViewerToolbar();
    renderPdfThumbs();
    if (state.viewerPdf.fitMode) {
      requestAnimationFrame(() => applyPdfDisplaySize());
    }
  }

  function togglePdfSearch(force = null) {
    if (state.viewerDesc?.kind !== "pdf") return;
    state.viewerPdf.searchOpen = force == null ? !state.viewerPdf.searchOpen : !!force;
    $("pdf-search-bar").hidden = !state.viewerPdf.searchOpen;
    updateViewerToolbar();
    if (state.viewerPdf.searchOpen) {
      requestAnimationFrame(() => {
        $("pdf-search-input").focus();
        $("pdf-search-input").select();
      });
    }
  }

  function renderPdfSearchResults() {
    const pdf = state.viewerPdf;
    const ul = $("pdf-search-results");
    const cnt = $("pdf-search-count");
    if (!pdf.searchQuery) {
      cnt.textContent = "";
      ul.hidden = true;
      ul.innerHTML = "";
      return;
    }
    const totalMatches = pdf.searchHits.reduce((acc, h) => acc + (h.count || 1), 0);
    cnt.textContent = pdf.searchHits.length
      ? `${pdf.searchIdx + 1}/${pdf.searchHits.length} (${totalMatches})`
      : "0";
    ul.hidden = pdf.searchHits.length === 0;
    ul.innerHTML = pdf.searchHits
      .map((h, i) => `
        <li>
          <button class="pdf-search-hit${i === pdf.searchIdx ? " active" : ""}" data-pdf-hit="${i}" type="button">
            <span class="pdf-search-hit-page mono">${t("Pág. {page} · {n} coinc.", { page: h.page, n: h.count })}</span>
            <span class="pdf-search-hit-snip">${escapeHtml(h.snippet)}</span>
          </button>
        </li>`)
      .join("");
  }

  async function runPdfSearch(query) {
    const pdf = state.viewerPdf;
    if (!pdf.path || !invoke) return [];
    const q = String(query || "").trim();
    pdf.searchQuery = q;
    if (!q) {
      pdf.searchHits = [];
      pdf.searchIdx = -1;
      renderPdfSearchResults();
      return [];
    }
    try {
      const hits = await invoke("search_pdf_text", { path: pdf.path, query: q });
      pdf.searchHits = hits || [];
      pdf.searchIdx = pdf.searchHits.length ? 0 : -1;
      renderPdfSearchResults();
      if (pdf.searchHits.length) {
        await renderPdfPage(pdf.searchHits[0].page);
      } else {
        showViewerHud(t("Sin coincidencias en el PDF"));
      }
      return pdf.searchHits;
    } catch (err) {
      showToast(String(err), "err");
      return [];
    }
  }

  async function pdfSearchStep(delta) {
    const pdf = state.viewerPdf;
    if (!pdf.searchHits.length) return;
    pdf.searchIdx = (pdf.searchIdx + delta + pdf.searchHits.length) % pdf.searchHits.length;
    renderPdfSearchResults();
    await renderPdfPage(pdf.searchHits[pdf.searchIdx].page);
  }

  async function exportCurrentPdfPage() {
    const pdf = state.viewerPdf;
    if (!pdf.path || !invoke) return;
    try {
      const out = await invoke("export_pdf_page_png", {
        path: pdf.path,
        page: pdf.page,
        scale: 2.0,
        output: null,
      });
      showToast(t("PNG guardado: {name}", { name: tabDisplayTitle(out) }), "ok");
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  async function copyPdfPageText() {
    const pdf = state.viewerPdf;
    if (!pdf.path || !invoke) return null;
    try {
      const text = (await invoke("extract_pdf_text", { path: pdf.path, page: pdf.page })) || "";
      if (!text.trim()) {
        showToast(t("Esta página no contiene texto seleccionable."));
        return "";
      }
      if (await copyPlainText(text)) {
        showToast(t("Texto copiado: {n} caracteres", { n: [...text].length.toLocaleString(state.lang) }), "ok");
      } else {
        showToast(t("No se pudo copiar el texto."), "err");
      }
      return text;
    } catch (err) {
      showToast(String(err), "err");
      return null;
    }
  }

  // ----- Firma: lienzo -----
  const SIGN_MAX_W = 600; // ancho máximo del RGBA que viaja por IPC

  function drawSignStroke(ctx, stroke) {
    const pts = stroke.points;
    ctx.strokeStyle = stroke.ink;
    ctx.fillStyle = stroke.ink;
    ctx.lineWidth = stroke.pen;
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    ctx.beginPath();
    if (pts.length === 1) {
      ctx.arc(pts[0].x, pts[0].y, stroke.pen / 2, 0, Math.PI * 2);
      ctx.fill();
      return;
    }
    ctx.moveTo(pts[0].x, pts[0].y);
    for (let i = 1; i < pts.length - 1; i++) {
      ctx.quadraticCurveTo(pts[i].x, pts[i].y, (pts[i].x + pts[i + 1].x) / 2, (pts[i].y + pts[i + 1].y) / 2);
    }
    const last = pts[pts.length - 1];
    ctx.lineTo(last.x, last.y);
    ctx.stroke();
  }

  function redrawSignCanvas() {
    const s = state.sign;
    const canvas = $("sign-canvas");
    const ctx = canvas.getContext("2d", { willReadFrequently: true });
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    if (s.image) {
      const k = Math.min(canvas.width / s.image.width, canvas.height / s.image.height);
      const w = s.image.width * k;
      const h = s.image.height * k;
      ctx.drawImage(s.image, (canvas.width - w) / 2, (canvas.height - h) / 2, w, h);
    }
    s.strokes.forEach((stroke) => drawSignStroke(ctx, stroke));
    $("sign-place").disabled = !s.image && !s.strokes.length;
  }

  // Prepara la imagen cargada; con «Quitar fondo blanco», el papel claro pasa a transparente.
  function prepareSignImage() {
    const s = state.sign;
    if (!s.bitmap) return;
    const k = Math.min(1, $("sign-canvas").width / s.bitmap.width);
    const c = document.createElement("canvas");
    c.width = Math.max(1, Math.round(s.bitmap.width * k));
    c.height = Math.max(1, Math.round(s.bitmap.height * k));
    const ctx = c.getContext("2d", { willReadFrequently: true });
    ctx.drawImage(s.bitmap, 0, 0, c.width, c.height);
    if ($("sign-remove-white").checked) {
      const img = ctx.getImageData(0, 0, c.width, c.height);
      const d = img.data;
      for (let i = 0; i < d.length; i += 4) {
        const light = Math.min(d[i], d[i + 1], d[i + 2]);
        d[i + 3] *= clamp((240 - light) / 60, 0, 1);
      }
      ctx.putImageData(img, 0, 0);
    }
    s.image = c;
  }

  async function loadSignImage(file) {
    if (!file) return;
    try {
      state.sign.bitmap = await createImageBitmap(file);
      prepareSignImage();
      redrawSignCanvas();
    } catch (_) {
      showToast(t("No se pudo leer esa imagen."), "err");
    }
  }

  function clearSignCanvas() {
    Object.assign(state.sign, { strokes: [], active: null, bitmap: null, image: null });
    redrawSignCanvas();
  }

  function openSignModal() {
    if (state.viewerDesc?.kind !== "pdf") return;
    endSignPlacement();
    redrawSignCanvas();
    $("pdf-sign-backdrop").hidden = false;
  }

  function closeSignModal() {
    $("pdf-sign-backdrop").hidden = true;
  }

  // Recorta el lienzo a la zona con tinta y limita su ancho.
  function trimmedSignature() {
    const src = $("sign-canvas");
    const { width: w, height: h } = src;
    const data = src.getContext("2d", { willReadFrequently: true }).getImageData(0, 0, w, h).data;
    let x0 = w, y0 = h, x1 = -1, y1 = -1;
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        if (data[(y * w + x) * 4 + 3] < 8) continue;
        if (x < x0) x0 = x;
        if (x > x1) x1 = x;
        if (y < y0) y0 = y;
        y1 = y;
      }
    }
    if (x1 < 0) return null;
    const cw = x1 - x0 + 1;
    const ch = y1 - y0 + 1;
    const k = Math.min(1, SIGN_MAX_W / cw);
    const out = document.createElement("canvas");
    out.width = Math.max(1, Math.round(cw * k));
    out.height = Math.max(1, Math.round(ch * k));
    const ctx = out.getContext("2d", { willReadFrequently: true });
    ctx.imageSmoothingQuality = "high";
    ctx.drawImage(src, x0, y0, cw, ch, 0, 0, out.width, out.height);
    return out;
  }

  // ----- Firma: colocación sobre la página -----
  // Alto normalizado que conserva la proporción de la firma en la página actual.
  function signHeightFor(width) {
    const { baseW, baseH } = state.viewerPdf;
    const { stamp } = state.sign;
    return (width * baseW * stamp.height) / (stamp.width * baseH);
  }

  function fitSignRect(rect) {
    const width = Math.min(clamp(rect.width, 0.03, 1), 1 / signHeightFor(1));
    const height = signHeightFor(width);
    return { x: clamp(rect.x, 0, 1 - width), y: clamp(rect.y, 0, 1 - height), width, height };
  }

  function positionSignBox() {
    const s = state.sign;
    if (!s.placing) return;
    s.rect = fitSignRect(s.rect);
    const box = $("pdf-sign-box");
    box.style.left = `${s.rect.x * 100}%`;
    box.style.top = `${s.rect.y * 100}%`;
    box.style.width = `${s.rect.width * 100}%`;
    box.style.height = `${s.rect.height * 100}%`;
  }

  function startSignPlacement() {
    const s = state.sign;
    const stamp = trimmedSignature();
    if (!stamp || state.viewerDesc?.kind !== "pdf" || !state.viewerPdf.baseW) return;
    closeSignModal();
    s.stamp = stamp;
    s.placing = true;
    $("pdf-sign-img").src = stamp.toDataURL();
    // Abajo a la derecha, pero dentro de lo que se ve si la página está ampliada
    const page = $("viewer-pdf-img").getBoundingClientRect();
    const view = $("pdf-canvas-wrap").getBoundingClientRect();
    const start = fitSignRect({ x: 0, y: 0, width: 0.3 });
    const right = clamp((view.right - page.left) / page.width, 0, 0.92);
    const bottom = clamp((view.bottom - page.top - 60) / page.height, 0, 0.92);
    s.rect = { ...start, x: right - start.width, y: bottom - start.height };
    $("pdf-sign-box").hidden = false;
    $("pdf-sign-bar").hidden = false;
    positionSignBox();
    updateViewerToolbar();
  }

  function endSignPlacement() {
    const s = state.sign;
    s.placing = false;
    s.drag = null;
    $("pdf-sign-box").hidden = true;
    $("pdf-sign-bar").hidden = true;
    updateViewerToolbar();
  }

  function beginSignDrag(e) {
    if (e.button !== 0 || !state.sign.placing) return;
    e.preventDefault();
    e.stopPropagation();
    state.sign.drag = {
      resize: e.target.id === "pdf-sign-handle",
      x: e.clientX,
      y: e.clientY,
      rect: state.sign.rect,
    };
    $("pdf-sign-box").setPointerCapture(e.pointerId);
  }

  function moveSignDrag(e) {
    const s = state.sign;
    if (!s.drag) return;
    const page = $("viewer-pdf-img").getBoundingClientRect();
    const dx = (e.clientX - s.drag.x) / page.width;
    const dy = (e.clientY - s.drag.y) / page.height;
    const o = s.drag.rect;
    if (s.drag.resize) {
      // Manda el eje que más crece y la esquina superior izquierda no se mueve
      const grow = Math.max((o.width + dx) / o.width, (o.height + dy) / o.height);
      const limit = Math.min((1 - o.x) / o.width, (1 - o.y) / o.height);
      s.rect = { ...o, width: o.width * Math.min(grow, limit) };
    } else {
      s.rect = { ...o, x: o.x + dx, y: o.y + dy };
    }
    positionSignBox();
  }

  async function saveSignedPdf() {
    const s = state.sign;
    const pdf = state.viewerPdf;
    if (!s.placing || s.saving || !invoke) return null;
    const reqId = state.viewerReqId;
    const page = pdf.page;
    const { width, height } = s.stamp;
    const pixels = s.stamp.getContext("2d").getImageData(0, 0, width, height).data;
    s.saving = true;
    $("pdf-sign-save").disabled = true;
    try {
      const res = await invoke("pdf_sign_cmd", {
        path: pdf.path,
        page,
        rgba: Array.from(pixels),
        imgWidth: width,
        imgHeight: height,
        rect: { ...s.rect },
        output: null,
      });
      showToast(t("PDF firmado: {path}", { path: res.output }), "ok");
      if (state.viewerReqId === reqId) {
        endSignPlacement();
        await openInViewer(res.output);
        if (page > 1 && state.viewerDesc?.path === res.output) await renderPdfPage(page);
      }
      return res;
    } catch (err) {
      showToast(String(err), "err");
      return null;
    } finally {
      s.saving = false;
      $("pdf-sign-save").disabled = false;
    }
  }

  async function editCurrentPdfInTool() {
    const pdf = state.viewerPdf;
    if (!pdf.path) return;
    const p = pdf.path;
    setView("pdf");
    if (!state.pdfList.some((x) => x.path.toLowerCase() === p.toLowerCase())) {
      await addPdfFiles([p]);
    }
  }

  function verifyVideoFrameAndMark(videoEl, reqId, desc, onReady = null) {
    const checkFrame = () => {
      if (state.viewerReqId !== reqId) return;
      if (videoEl.readyState >= 2 && videoEl.videoWidth > 0 && videoEl.videoHeight > 0) {
        try {
          const canvas = document.createElement("canvas");
          canvas.width = 4;
          canvas.height = 4;
          const ctx = canvas.getContext("2d");
          ctx.drawImage(videoEl, 0, 0, 4, 4);
          const data = ctx.getImageData(0, 0, 4, 4).data;
          const nonBlank = data.some((x, idx) => idx % 4 !== 3 && x > 20);
          state.viewerFrameVerified = nonBlank;
        } catch (_) {
          state.viewerFrameVerified = true;
        }
        if (typeof videoEl.webkitAudioDecodedByteCount === "number") {
          state.viewerAudioBytes = videoEl.webkitAudioDecodedByteCount;
        }
        $("viewer-info").textContent = `${videoEl.videoWidth}×${videoEl.videoHeight} · ${formatBytes(desc.size)}`;
        if (!state.viewerFirstMarkSent) {
          state.viewerFirstMarkSent = true;
          markTiming(`se ve ${desc.name}`);
        }
        if (onReady) onReady();
      }
    };
    if (typeof videoEl.requestVideoFrameCallback === "function") {
      videoEl.requestVideoFrameCallback(() => checkFrame());
    } else {
      requestAnimationFrame(checkFrame);
    }
  }

  // El segundo callback llega después de la composición del primer frame.
  const painted = () => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));

  function renderCloudMessage() {
    $("viewer-cloud-msg").textContent = t("«{name}» está solo en OneDrive. Navaja no lo descarga para enseñarlo.", { name: state.viewerDesc.name });
  }

  async function openInViewer(pathOrDescriptor, initial = false) {
    const reqId = ++state.viewerReqId;
    state.viewerPlan = null;
    state.viewerFrameVerified = false;
    state.viewerAudioBytes = null;
    state.viewerError = null;
    state.viewerFirstMarkSent = false;
    hideViewerHud();

    const imgEl = $("viewer-img");
    const gridEl = $("viewer-grid");
    const vidEl = $("viewer-video");
    const audWrap = $("viewer-audio-wrap");
    const audEl = $("viewer-audio");
    const pdfWrap = $("viewer-pdf-wrap");
    const cloudEl = $("viewer-cloud-notice");

    // Pausa mutua y limpieza limpia del medio previo
    stopAudioRaf();
    clearTimeout(state.viewerPdf.renderTimer);
    if (state.viewerAudio.decodeAbort) {
      state.viewerAudio.decodeAbort.abort();
      state.viewerAudio.decodeAbort = null;
    }
    vidEl.pause();
    vidEl.removeAttribute("src");
    vidEl.load();
    audEl.pause();
    audEl.removeAttribute("src");
    audEl.load();

    imgEl.hidden = true;
    imgEl.classList.remove("transformed", "pixelated");
    imgEl.style.width = "";
    imgEl.style.height = "";
    imgEl.style.transform = "";
    imgEl.style.clipPath = "";
    gridEl.hidden = true;
    vidEl.hidden = true;
    audWrap.hidden = true;
    if (pdfWrap) pdfWrap.hidden = true;
    $("pdf-search-bar").hidden = true;
    $("pdf-thumbs-drawer").hidden = true;
    cloudEl.hidden = true;

    const p = state.viewerPhoto;
    p.scale = 1;
    p.panX = 0;
    p.panY = 0;
    p.rot = 0;
    p.flipH = false;
    p.crop = null;
    p.savedEdit = "";
    closeCropUi();
    closeSignModal();
    endSignPlacement();
    p.fitMode = true;
    p.panning = false;
    p.hoverPixel = null;
    p.offscreen = null;
    p.offscreenCtx = null;
    p.offscreenSrc = null;
    $("viewer-stage").classList.remove("pan-ready", "panning", "eyedropper-active");

    let desc = typeof pathOrDescriptor === "string"
      ? await invoke("open_media_descriptor", { path: pathOrDescriptor })
      : pathOrDescriptor;
    if (state.viewerReqId !== reqId) return desc;

    state.viewerDesc = desc;
    $("viewer-path").textContent = desc.path;
    $("viewer-info").textContent = formatBytes(desc.size);
    setView("viewer");
    if (desc.kind !== "audio" && desc.kind !== "video") {
      state.viewerQueueOpen = false;
    }
    updateViewerToolbar();
    renderViewerQueue();

    if (desc.cloud_only) {
      cloudEl.hidden = false;
      renderCloudMessage();
      updateTopbar();
      return desc;
    }

    if (desc.kind === "pdf" && desc.pdf_page_base_url) {
      const pdf = state.viewerPdf;
      pdf.page = 1;
      pdf.pageCount = Math.max(1, desc.page_count || 1);
      pdf.scale = 1.25;
      pdf.renderedScale = 0;
      pdf.fitMode = true;
      pdf.darkPaper = false;
      pdf.thumbsOpen = false;
      pdf.thumbsRenderedPath = null;
      pdf.searchOpen = false;
      pdf.searchQuery = "";
      pdf.searchHits = [];
      pdf.searchIdx = -1;
      pdf.baseUrl = desc.pdf_page_base_url;
      pdf.path = desc.path;
      pdf.baseW = 0;
      pdf.baseH = 0;
      $("pdf-search-input").value = "";
      $("pdf-search-results").hidden = true;
      $("pdf-search-results").innerHTML = "";
      $("pdf-search-count").textContent = "";
      pdfWrap.classList.remove("pdf-dark");
      pdfWrap.hidden = false;
      updateTopbar();
      updateViewerToolbar();
      await renderPdfPage(1, { initial, fitMode: true });
      if (state.viewerReqId === reqId) {
        await painted();
      }
      return desc;
    }

    if (desc.kind === "image" && desc.media_url) {
      imgEl.hidden = false;
      imgEl.src = desc.media_url;
      loadViewerSiblings(desc, reqId);
      try {
        await imgEl.decode();
        if (state.viewerReqId !== reqId) return desc;
        resetPhotoTransform(false);
        await painted();
        if (state.viewerReqId !== reqId) return desc;
        state.viewerFrameVerified = imgEl.naturalWidth > 0 && imgEl.naturalHeight > 0;
        if (!initial && state.viewerFrameVerified) {
          state.viewerFirstMarkSent = true;
          await markTiming("foto visible");
          await markTiming("se ve " + desc.name);
        }
      } catch (e) {
        if (state.viewerReqId === reqId) state.viewerError = String(e);
      }
      return desc;
    }

    if (desc.kind === "audio" && desc.media_url) {
      audWrap.hidden = false;
      audEl.muted = state.muted;
      audEl.volume = Number($("audio-vol-slider").value) || 1;
      audEl.playbackRate = state.viewerAudio.speeds[state.viewerAudio.speedIdx];
      audEl.src = desc.media_url;
      updateAudioTrackMeta();
      updateAudioUi();
      loadViewerSiblings(desc, reqId);
      decodeRealWaveform(desc, reqId);
      setupMediaSession(desc, audEl);

      let resolveReady = null;
      const readyPromise = initial
        ? new Promise((resolve) => {
            let done = false;
            resolveReady = () => { if (!done) { done = true; resolve(); } };
            setTimeout(resolveReady, 2000);
          })
        : null;

      const onAudioReady = async () => {
        if (state.viewerReqId !== reqId) return;
        state.viewerFrameVerified = true;
        updateAudioUi();
        const durTxt = Number.isFinite(audEl.duration) ? ` · ${formatClock(audEl.duration)}` : "";
        $("viewer-info").textContent = `${(desc.ext || "AUDIO").toUpperCase()}${durTxt} · ${formatBytes(desc.size)}`;
        if (!state.viewerFirstMarkSent) {
          state.viewerFirstMarkSent = true;
          await painted();
          if (state.viewerReqId === reqId) {
            await markTiming(`se ve ${desc.name}`);
          }
        }
        if (resolveReady) resolveReady();
      };

      audEl.addEventListener("loadedmetadata", onAudioReady, { once: true });
      audEl.addEventListener("canplay", onAudioReady, { once: true });
      audEl.addEventListener("error", () => {
        if (state.viewerReqId === reqId) state.viewerError = "Error al cargar el audio";
        if (resolveReady) resolveReady();
      }, { once: true });

      audEl.play().then(() => {
        if (state.viewerReqId === reqId) startAudioRaf();
      }).catch(() => {});

      if (readyPromise) await readyPromise;
      return desc;
    }

    if (desc.kind === "video" && desc.media_url) {
      vidEl.hidden = false;
      vidEl.muted = state.muted || true;
      vidEl.autoplay = true;
      vidEl.playsInline = true;
      vidEl.preload = "auto";
      vidEl.loop = state.viewerVideo.repeat;
      vidEl.playbackRate = state.viewerVideo.speeds[state.viewerVideo.speedIdx];
      loadViewerSiblings(desc, reqId);
      setupMediaSession(desc, vidEl);

      const cached = desc.cached_plan;
      if (cached) {
        state.viewerPlan = cached;
        updateTopbar();
      }

      let resolveFirstFrame = null;
      const firstFramePromise = initial
        ? new Promise((resolve) => {
            let done = false;
            resolveFirstFrame = () => {
              if (!done) {
                done = true;
                resolve();
              }
            };
            setTimeout(resolveFirstFrame, 2500);
          })
        : null;

      const startPlayback = (srcUrl) => {
        if (state.viewerReqId !== reqId) return;
        vidEl.src = srcUrl;
        vidEl.playbackRate = state.viewerVideo.speeds[state.viewerVideo.speedIdx];
        const onFrameTrigger = () => verifyVideoFrameAndMark(vidEl, reqId, desc, resolveFirstFrame);
        vidEl.addEventListener("loadeddata", onFrameTrigger, { once: true });
        vidEl.addEventListener("playing", onFrameTrigger, { once: true });
        vidEl.addEventListener("error", () => { if (resolveFirstFrame) resolveFirstFrame(); }, { once: true });
        vidEl.play().catch(() => {});
      };

      // Solapar ffprobe con la precarga nativa cuando el contenedor lo permite.
      if (cached && cached.needs_transcode && cached.transcode_url) {
        startPlayback(cached.transcode_url);
        if (firstFramePromise) await firstFramePromise;
        return desc;
      }
      if (desc.preload_native_hint) {
        startPlayback(desc.media_url);
      }

      if (!cached) {
        invoke("probe_video_plan", {
          path: desc.path,
          size: desc.size,
          mtimeMs: desc.mtime_ms,
        }).then((plan) => {
          if (state.viewerReqId !== reqId) return;
          state.viewerPlan = plan;
          updateTopbar();
          if (plan.needs_transcode && plan.transcode_url) {
            // Caso separado explicitamente: HEVC con transcodificacion o audio incompatible.
            startPlayback(plan.transcode_url);
          } else if (!desc.preload_native_hint) {
            startPlayback(desc.media_url);
          }
        }).catch((e) => {
          if (state.viewerReqId !== reqId) return;
          state.viewerError = String(e);
          if (resolveFirstFrame) resolveFirstFrame();
        });
      }
      if (firstFramePromise) await firstFramePromise;
      return desc;
    }

    return desc;
  }

  async function actionOpenEntry(entry) {
    if (!entry) return;
    const tab = activeTab();
    if (entry.is_dir) {
      await loadTabDirectory(tab, entry.full_path);
    } else if (entry.kind === "image" || entry.kind === "video" || entry.kind === "audio" || entry.kind === "pdf") {
      try {
        await openInViewer(entry.full_path);
      } catch (err) {
        showToast(String(err), "err");
      }
    } else {
      try {
        await invoke("open_file_default", { path: entry.full_path });
      } catch (err) {
        showToast(String(err), "err");
      }
    }
  }

  async function actionRevealEntry(entry) {
    if (!entry) return;
    try {
      await invoke("reveal_file", { path: entry.full_path });
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  async function sendSelectedToConvert() {
    const tab = activeTab();
    const paths = getSelectedEntries(tab)
      .filter(isConvertible)
      .map((e) => e.full_path);
    if (!paths.length) return;
    setView("convert");
    await addFilesToQueue(paths);
  }

  async function sendSelectedToPdf() {
    const tab = activeTab();
    const paths = getSelectedEntries(tab)
      .filter((e) => !e.is_dir && e.kind === "pdf")
      .map((e) => e.full_path);
    if (!paths.length) return;
    setView("pdf");
    await addPdfFiles(paths);
  }

  // ========= CONVERTIR =========
  function currentTargetLabel() {
    if (state.mode === "image") return state.imageFormat.toUpperCase();
    if (state.mode === "audio") return state.audioFormat.toUpperCase();
    if (state.mode === "data") return state.dataFormat.toUpperCase();
    if (state.mode === "doc") return state.docFormat.toUpperCase();
    if (state.mode === "zip") return state.zipOp === "extract" ? t("EXTRAER") : "ZIP";
    const custom = $("vid-custom-mb").value.trim();
    const limitLabel = custom ? `${custom} MB` : state.videoPreset.toUpperCase();
    return state.videoFormat === "mp4"
      ? limitLabel
      : `${state.videoFormat.toUpperCase()} · ${limitLabel}`;
  }

  // Entradas que admite cada modo, para la zona vacía
  const MODE_INPUTS = {
    image: "PNG · JPG · HEIC · AVIF · WEBP · BMP · GIF · TIFF · ICO · TGA · QOI",
    video: "MP4 · MOV · MKV · AVI · WEBM · M4V · TS",
    audio: "MP3 · M4A · WAV · FLAC · OGG · OPUS · AAC · WMA · MP4 · MOV · MKV",
    data: "CSV · TSV · JSON · JSONL · XLSX · XLS · ODS",
    doc: "MD · HTML · TXT",
  };

  // La calidad solo cuenta en JPG; el color de fondo, en los formatos sin transparencia.
  function updateImageOptions() {
    $("img-quality-section").hidden = state.imageFormat !== "jpg";
    $("img-bg-section").hidden = !["jpg", "bmp"].includes(state.imageFormat);
  }

  function setMode(mode) {
    state.mode = mode;
    document.querySelectorAll("#mode-segmented .seg").forEach((b) => {
      b.classList.toggle("active", b.dataset.mode === mode);
    });
    $("inspector-image").hidden = mode !== "image";
    $("inspector-video").hidden = mode !== "video";
    $("inspector-audio").hidden = mode !== "audio";
    $("inspector-data").hidden = mode !== "data";
    $("inspector-doc").hidden = mode !== "doc";
    $("inspector-zip").hidden = mode !== "zip";
    updateRunLabel();
    if ((mode === "video" || mode === "audio") && !state.capabilitiesLoaded) {
      loadSystemStatus();
    }
    renderQueue();
  }

  function updateRunLabel() {
    const mode = state.mode;
    $("run-action-btn").textContent = t(
      mode === "image" ? "Convertir imágenes" :
      mode === "video" ? "Encoger vídeo" :
      mode === "audio" ? "Convertir audio" :
      mode === "data" ? "Convertir datos" :
      mode === "doc" ? "Convertir documentos" :
      state.zipOp === "extract" ? "Extraer ZIP" : "Crear ZIP"
    );
    const n = pendingItems().length;
    if (n && n < state.queue.length) $("run-action-btn").textContent += ` (${n})`;
    $("run-action-btn").disabled = !n || state.busy;
    const failed = failedItems().length;
    $("conv-retry-btn").hidden = !failed || state.busy || !state.batchResult;
    $("conv-retry-btn").textContent = t("Reintentar {n}", { n: failed });
  }

  function updateAudioBitrate() {
    const lossless = ["wav", "flac"].includes(state.audioFormat);
    document.querySelectorAll("#audio-bitrate-segmented .seg").forEach((b) => {
      b.classList.toggle("active", !lossless && Number(b.dataset.kbps) === state.audioBitrate);
      b.disabled = lossless;
    });
    $("audio-bitrate-note").hidden = !lossless;
  }

  function queueMeta(item) {
    if (item.image) return `${item.image.width}×${item.image.height} · ${item.human_size}`;
    if (item.video) {
      const v = item.video;
      return `${v.width}×${v.height} · ${v.fps.toFixed(0)} fps · ${decimal(v.duration_secs.toFixed(1))} s · ${item.human_size}${v.is_hdr ? " · HDR" : ""}`;
    }
    if (item.table) return `${t("{rows} filas × {cols} col.", { rows: item.table.rows, cols: item.table.columns })} · ${item.human_size}`;
    if (item.kind === "audio" && Number(item.ffprobe?.format?.duration) > 0) {
      return `${formatClock(Number(item.ffprobe.format.duration))} · ${item.human_size}`;
    }
    return item.error || item.human_size;
  }

  // «Copiar como ruta de acceso» de Windows da varias rutas entre comillas
  function splitPaths(raw) {
    const quoted = [...raw.matchAll(/"([^"]+)"/g)].map((m) => m[1]);
    return quoted.length ? quoted : [raw];
  }

  // ¿Sabe el modo actual qué hacer con este archivo?
  function itemFits(item) {
    const ext = item.ext.toLowerCase();
    if (state.mode === "zip") return state.zipOp === "create" || ext === "zip";
    const family = convertFamily(item.kind, ext);
    if (family === state.mode) return true;
    if (state.mode === "audio") return family === "video";
    if (state.mode === "video") return ext === "gif";
    return state.mode === "data" && ["md", "markdown", "html", "htm"].includes(ext);
  }

  // Ajustes del modo tal como los recibe el backend
  function batchSettings() {
    const mode = state.mode;
    const outputDir = mode === "zip" ? null : $({ image: "img-outdir", video: "vid-outdir" }[mode] || `${mode}-outdir`).value.trim() || null;
    if (mode === "image") {
      return {
        format: state.imageFormat,
        quality: Number($("img-quality").value) || 85,
        maxSide: Number($("img-max-side").value) || 0,
        background: $("img-bg").value.trim() || "#ffffff",
        outputDir,
        overwrite: $("img-overwrite").checked,
      };
    }
    if (mode === "video") {
      return {
        presetOrMb: $("vid-custom-mb").value.trim() || state.videoPreset,
        format: state.videoFormat,
        gpu: $("vid-gpu").checked,
        keepFps: $("vid-keep-fps").checked,
        outputDir,
      };
    }
    if (mode === "audio") {
      return { target: state.audioFormat, bitrateKbps: state.audioBitrate, outputDir, overwrite: $("audio-overwrite").checked };
    }
    if (mode === "zip") return { op: state.zipOp, output: $("zip-output-path").value.trim() || null };
    return { format: mode === "doc" ? state.docFormat : state.dataFormat, kind: mode, outputDir, overwrite: $(`${mode}-overwrite`).checked };
  }

  const settingsKey = () => state.mode + JSON.stringify(batchSettings());

  // Lo que hará el botón principal: lo que falta con estos ajustes o, si está todo hecho, todo otra vez.
  function pendingItems() {
    const fits = state.queue.filter(itemFits);
    if (state.mode === "zip" && state.zipOp === "create") return fits;
    const key = settingsKey();
    const pending = fits.filter((item) => item.status !== "done" || item.doneWith !== key);
    return pending.length ? pending : fits;
  }

  const failedItems = () => state.queue.filter((item) => item.status === "error" && itemFits(item));

  // Al convertir solo una parte, «Sobrescribir» no debe pisar a otro archivo del lote:
  // el backend protege las entradas y salidas que recibe, no las que se quedan fuera.
  function clashesWithRest(batch, outputDir) {
    const key = (path) => {
      const name = tabDisplayTitle(path).replace(/\.[^.]+$/, "");
      return (outputDir ? name : `${parentOf(path)}\\${name}`).toLowerCase();
    };
    const running = new Set(batch);
    const rest = new Set();
    for (const item of state.queue) {
      if (running.has(item)) continue;
      rest.add(key(item.path));
      if (item.output) rest.add(key(item.output));
    }
    return batch.some((item) => rest.has(key(item.path)));
  }

  const PREF_STATE = {
    imageFormat: "string", videoPreset: "string", videoFormat: "string", audioFormat: "string",
    audioBitrate: "number", dataFormat: "string", docFormat: "string",
  };
  const PREF_SWITCHES = ["vid-gpu", "vid-keep-fps", "vid-autocopy"];

  // Se recuerdan formatos y calidad; carpeta de salida, tamaño y «Sobrescribir», no: cambian en silencio el resultado.
  function saveConvertPrefs() {
    const prefs = { quality: Number($("img-quality").value) };
    for (const key of Object.keys(PREF_STATE)) prefs[key] = state[key];
    for (const id of PREF_SWITCHES) prefs[id] = $(id).checked;
    const text = JSON.stringify(prefs);
    if (text === state.savedPrefs) return;
    state.savedPrefs = text;
    try { localStorage.setItem("navaja_convert", text); } catch (_) {}
  }

  function loadConvertPrefs() {
    let prefs;
    try { prefs = JSON.parse(localStorage.getItem("navaja_convert") || "null"); } catch (_) {}
    if (!prefs || typeof prefs !== "object") return;
    for (const [key, type] of Object.entries(PREF_STATE)) if (typeof prefs[key] === type) state[key] = prefs[key];
    for (const id of PREF_SWITCHES) if (typeof prefs[id] === "boolean") $(id).checked = prefs[id];
    if (prefs.quality >= 1 && prefs.quality <= 100) {
      $("img-quality").value = prefs.quality;
      $("img-quality-val").textContent = $("img-quality").value;
    }
    if (!["mp4", "webm", "gif"].includes(state.videoFormat)) state.videoFormat = "mp4";
    if (![128, 192, 256, 320].includes(state.audioBitrate)) state.audioBitrate = 192;
    document.querySelectorAll("#video-format-segmented .seg").forEach((b) => b.classList.toggle("active", b.dataset.vfmt === state.videoFormat));
  }

  async function openQueueItem(item) {
    const path = item.output || item.path;
    const kind = item.output ? item.outputKind : item.kind;
    try {
      if (kind === "dir") {
        setView("files");
        activeTab().searchMode = false;
        await loadTabDirectory(activeTab(), path);
      } else if (["image", "video", "audio", "pdf"].includes(kind)) await openInViewer(path);
      else await invoke("open_file_default", { path });
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  async function addFilesToQueue(rawPaths) {
    const cleaned = rawPaths
      .map((p) => String(p).trim().replace(/^"(.*)"$/, "$1"))
      .filter(Boolean);
    if (!cleaned.length) return;

    const existing = new Set(state.queue.map((q) => q.path.toLowerCase()));
    const fresh = cleaned.filter((p) => {
      const key = p.toLowerCase();
      if (existing.has(key)) return false;
      existing.add(key);
      return true;
    });
    if (!fresh.length) {
      showToast(t("Esos archivos ya están en el lote."));
      return;
    }

    try {
      const probed = await invoke("probe_files", { paths: fresh });
      const families = new Set();
      // En modo Audio un vídeo aporta su pista de sonido: no se cambia de modo por él
      const keepAudio = state.mode === "audio"
        && (state.modePicked === "audio" || state.queue.some((q) => q.kind === "audio"));
      // La cola puede cambiar mientras el motor lee los metadatos.
      const queued = new Set(state.queue.map((item) => item.path.toLowerCase()));
      for (const item of probed) {
        const path = item.path.toLowerCase();
        if (queued.has(path)) continue;
        queued.add(path);
        const family = convertFamily(item.kind, item.ext);
        if (family) families.add(family);

        state.queue.push({
          path: item.path,
          name: item.name,
          ext: item.ext || "?",
          kind: item.kind,
          size: item.size,
          meta: () => queueMeta(item),
          status: item.error ? "error" : "idle",
          output: null,
          detail: item.error || "",
        });
      }
      let [only] = families;
      if (families.size > 1 && !state.queue.some(itemFits)) {
        // Lote mezclado y nada encaja en este modo: el de la familia con más archivos
        const count = (f) => state.queue.filter((q) => convertFamily(q.kind, q.ext) === f).length;
        only = [...families].sort((a, b) => count(b) - count(a))[0];
        families.clear();
        families.add(only);
      }
      // «Crear ZIP» elegido a mano vale para cualquier archivo
      const keepZip = state.mode === "zip" && state.modePicked === "zip" && only !== "zip";
      if (families.size === 1 && !state.busy && !keepZip && !(only === "video" && keepAudio)) {
        if (only === "zip") {
          state.zipOp = "extract";
          document.querySelectorAll("#zip-op-segmented .seg").forEach((b) => {
            b.classList.toggle("active", b.dataset.zipop === state.zipOp);
          });
        }
        setMode(only);
      }
      renderQueue();
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  function renderQueue() {
    const empty = state.queue.length === 0;
    $("empty-spec").hidden = !empty;
    $("queue-list").hidden = empty;
    $("empty-formats").textContent = MODE_INPUTS[state.mode]
      || (state.zipOp === "extract" ? "ZIP" : t("Cualquier archivo o carpeta"));
    $("clear-queue-btn").disabled = empty || state.busy;
    updateRunLabel();

    const ul = $("queue-list");
    const target = currentTargetLabel();
    ul.innerHTML = state.queue
      .map((item, idx) => {
        // Lo ya hecho o en marcha se queda como está aunque se cambie de modo
        const fits = ["done", "running"].includes(item.status) || itemFits(item);
        const tagClass =
          !fits ? "tag" :
          item.status === "running" ? "tag running" :
          item.status === "done" ? "tag done" :
          item.status === "error" ? "tag err" : "tag";
        const metaClass =
          !fits ? "row-meta" :
          item.status === "done" ? "row-meta mono ok" :
          item.status === "error" ? "row-meta err" : "row-meta mono";
        // Los textos traducibles llegan como función para seguir al idioma activo
        const detail = !fits ? () => t("No se convierte en este modo") : item.detail || item.meta;
        const metaText = typeof detail === "function" ? detail() : detail;
        const outBtns = item.output
          ? `<button class="icon-btn" data-copy-idx="${idx}" type="button">${t("Copiar")}</button>
             <button class="icon-btn" data-reveal-idx="${idx}" type="button">${t("Ver")}</button>`
          : "";
        return `
          <li class="queue-row${fits ? "" : " off"}" data-queue-idx="${idx}">
            <div class="row-thumb">${escapeHtml(item.ext.toUpperCase())}</div>
            <div class="row-main">
              <div class="row-name" title="${escapeHtml(item.path)}">${escapeHtml(item.name)}</div>
              <div class="${metaClass}" title="${escapeHtml(metaText)}">${escapeHtml(metaText)}</div>
            </div>
            <div class="${tagClass}">
              <span class="tag-text">${escapeHtml(item.ext.toUpperCase())}${fits ? ` → ${escapeHtml(item.status === "idle" ? target : item.target || target)}` : ""}</span>
            </div>
            <div class="row-actions">
              ${outBtns}
              <button class="icon-btn" data-remove-idx="${idx}" type="button" ${state.busy ? "disabled" : ""}>${t("Quitar")}</button>
            </div>
          </li>`;
      })
      .join("");
  }

  // progress() añade «2/5» cuando el lote va archivo a archivo
  function startBatchProgress(label, progress = () => "") {
    clearInterval(state.batchTimerId);
    const startedAt = performance.now();
    state.lastOutputs = [];
    state.batchResult = null;
    for (const id of ["batch-summary", "batch-timing", "conv-open-dir-btn", "conv-copy-all-btn", "conv-stop-btn"]) $(id).hidden = true;
    $("convert-progress-bar").hidden = false;
    $("convert-progress-bar").classList.add("running");
    const tick = () => {
      $("conv-prog-text").textContent = `${t(label)}${progress()} · ${decimal(((performance.now() - startedAt) / 1000).toFixed(1))} s`;
    };
    tick();
    state.batchTimerId = setInterval(tick, 180);
    return tick;
  }

  // result: { ok, ms, summary(), message(), outputs, bytesIn, bytesOut } o { ok: false, error }
  function finishBatchProgress(result) {
    clearInterval(state.batchTimerId);
    state.batchTimerId = 0;
    state.batchResult = result;
    // Todos los resultados que siguen en la lista, no solo los del último intento
    state.lastOutputs = [...new Set(state.queue.map((item) => item.output).filter(Boolean))];
    $("conv-stop-btn").hidden = true;
    renderBatchResult();
    // La barra ya cuenta el resultado: el aviso solo hace falta fuera de esta vista
    if (result.error) showToast(result.error, "err");
    else if (state.view !== "convert") showToast(result.message(), result.ok ? "ok" : "err");
  }

  function renderBatchResult() {
    const r = state.batchResult;
    if (!r) return;
    $("convert-progress-bar").classList.remove("running");
    const badge = $("batch-summary");
    badge.hidden = !!r.error;
    badge.className = `badge ${r.ok ? "ok" : "err"}`;
    $("batch-timing").hidden = !!r.error;
    $("conv-open-dir-btn").hidden = $("conv-copy-all-btn").hidden = !state.lastOutputs.length;
    if (r.error) {
      $("conv-prog-text").textContent = r.error;
      return;
    }
    badge.textContent = r.summary();
    $("batch-timing").textContent = formatMs(r.ms);
    let savings = "";
    if (r.bytesIn > 0 && r.bytesOut > 0) {
      const pct = Math.round((1 - r.bytesOut / r.bytesIn) * 100);
      savings = `${formatBytes(r.bytesIn)} → ${formatBytes(r.bytesOut)}`;
      if (pct) savings += ` · ${t(pct > 0 ? "{n} % menos" : "{n} % más", { n: Math.abs(pct) })}`;
    }
    $("conv-prog-text").textContent = r.stopped ? t("Parado. El resto sigue pendiente.") : savings;
  }

  function applyItemResult(item, r, sum, failText, extra = () => "") {
    if (r.status !== "done") {
      item.status = "error";
      item.detail = r.error || (() => t(failText));
      return;
    }
    item.status = "done";
    item.output = r.output;
    item.detail = () => `${formatBytes(r.input_bytes)} → ${formatBytes(r.output_bytes)}${extra(r)}`;
    if (r.output) sum.outputs.push(r.output);
    sum.bytesIn += r.input_bytes || 0;
    sum.bytesOut += r.output_bytes || 0;
    sum.done++;
  }

  const videoDetail = (r) => [
    "",
    r.fast_remux ? "remux" : r.encoder,
    r.target_fps ? `${r.target_fps} fps` : null,
    r.hdr_to_sdr ? "HDR→SDR" : null,
    formatMs(r.elapsed_ms),
  ].filter((x) => x != null).join(" · ");

  const BATCH_LABELS = {
    image: "Convirtiendo imágenes",
    video: "Encogiendo vídeo",
    audio: "Convirtiendo audio",
    data: "Convirtiendo datos",
    doc: "Convirtiendo documentos",
  };

  async function runActiveBatch(only = null) {
    if (state.busy) return;
    const batch = only || pendingItems();
    if (!batch.length) return;
    const mode = state.mode;
    const zipOp = state.zipOp;
    const settings = batchSettings();
    const key = settingsKey();
    const target = currentTargetLabel();
    const autoCopy = mode === "video" && $("vid-autocopy").checked;
    if (settings.overwrite && clashesWithRest(batch, settings.outputDir)) settings.overwrite = false;
    // El backend ya hace vídeo, audio y ZIP de uno en uno: así se ve el avance y se puede parar.
    // Con «Sobrescribir», el audio va junto para que no se pisen dos entradas con el mismo nombre.
    const oneByOne = mode === "video" || (mode === "audio" && !settings.overwrite) || (mode === "zip" && zipOp === "extract");
    const runningLabel = BATCH_LABELS[mode] || (zipOp === "extract" ? "Extrayendo ZIP" : "Creando ZIP");
    const outputKind = mode === "zip" ? (zipOp === "extract" ? "dir" : "file")
      : mode === "video" ? (settings.format === "gif" ? "image" : "video")
      : ["image", "audio"].includes(mode) ? mode : "file";

    state.busy = true;
    state.stopBatch = false;
    const setRunning = (item) => {
      item.status = "running";
      item.detail = () => `${t(runningLabel)}...`;
    };
    for (const item of batch) {
      item.target = target;
      item.output = null;
      item.outputKind = outputKind;
      item.doneWith = key;
      if (oneByOne) {
        item.status = "waiting";
        item.detail = () => t("En espera");
      } else setRunning(item);
    }
    let current = 0;
    const many = oneByOne && batch.length > 1;
    const showProgress = startBatchProgress(runningLabel, () => (many ? ` ${current}/${batch.length}` : ""));
    if (many) {
      $("conv-stop-btn").hidden = false;
      $("conv-stop-btn").disabled = false;
      $("conv-stop-btn").textContent = t("Parar");
    }
    renderQueue();

    const startedAt = performance.now();
    const sum = { bytesIn: 0, bytesOut: 0, outputs: [], done: 0, total: batch.length };
    const convert = async (items) => {
      const paths = items.map((q) => q.path);
      if (mode === "zip") {
        const res = await invoke("zip_extract_cmd", { path: paths[0], outputDir: settings.output });
        items[0].status = "done";
        items[0].output = res.output_dir;
        items[0].detail = () => `${tn(res.files, "{n} archivo extraído", "{n} archivos extraídos")} · ${formatBytes(res.bytes)}`;
        sum.outputs.push(res.output_dir);
        sum.done++;
        return;
      }
      const command = { image: "convert_images", video: "shrink_videos", audio: "convert_audio_files" }[mode] || "convert_data_files";
      const res = await invoke(command, { paths, ...settings, ...(mode === "video" ? { autoCopy: false } : {}) });
      const failText = mode === "video" ? "Error al encoger" : "Error al convertir";
      items.forEach((item, i) => applyItemResult(item, res.items[i] || { status: "error" }, sum, failText, mode === "video" ? videoDetail : undefined));
    };

    try {
      if (mode === "zip" && zipOp === "create") {
        await runZipCreate(batch, settings.output);
        return;
      }
      if (oneByOne) {
        for (const item of batch) {
          if (state.stopBatch) break;
          current++;
          showProgress();
          setRunning(item);
          renderQueue();
          try {
            await convert([item]);
          } catch (err) {
            item.status = "error";
            item.detail = String(err);
          }
        }
      } else {
        await convert(batch);
      }
      let copied = false;
      if (autoCopy && sum.outputs.length) {
        copied = await invoke("copy_to_clipboard", { paths: sum.outputs }).then(() => true, (err) => {
          showToast(String(err), "err");
          return false;
        });
      }
      const stopped = batch.some((item) => item.status === "waiting");
      const ok = sum.done === sum.total;
      const ms = performance.now() - startedAt;
      finishBatchProgress({
        ...sum,
        ok,
        stopped,
        ms,
        summary: () => t(mode === "zip" ? "{ok}/{total} extraídos" : copied ? "{ok}/{total} · Copiado" : "{ok}/{total} listos", { ok: sum.done, total: sum.total }),
        message: () => ok
          ? t(copied ? "Vídeo listo y copiado al portapapeles ({time})" : "Lote completado en {time}", { time: formatMs(ms) })
          : stopped ? t("Parado. El resto sigue pendiente.") : t("Lote terminado con avisos"),
      });
    } catch (err) {
      for (const item of batch) {
        if (item.status === "running") { item.status = "error"; item.detail = String(err); }
      }
      finishBatchProgress({ ok: false, error: String(err) });
    } finally {
      for (const item of batch) {
        if (item.status === "waiting") { item.status = "idle"; item.detail = ""; }
      }
      state.busy = false;
      renderQueue();
    }
  }

  async function runZipCreate(batch, output) {
    const res = await invoke("zip_create_cmd", { paths: batch.map((q) => q.path), output });
    for (const item of batch) {
      item.status = "done";
      item.output = res.output;
      item.detail = () => t("En {name}", { name: tabDisplayTitle(res.output) });
    }
    finishBatchProgress({
      ok: true,
      ms: res.elapsed_ms,
      bytesIn: res.input_bytes,
      bytesOut: res.output_bytes,
      summary: () => tn(res.files, "{n} archivo → ZIP", "{n} archivos → ZIP"),
      message: () => t("ZIP creado ({size}) en {time}", { size: formatBytes(res.output_bytes), time: formatMs(res.elapsed_ms) }),
    });
  }

  // ========= VISTA PDF =========
  async function addPdfFiles(rawPaths) {
    const cleaned = rawPaths
      .map((p) => String(p).trim().replace(/^"(.*)"$/, "$1"))
      .filter((p) => p.toLowerCase().endsWith(".pdf"));
    if (!cleaned.length) {
      showToast(t("Selecciona archivos con extensión .pdf."), "err");
      return;
    }
    // probe_files informa de cada PDF por separado en una sola llamada al motor.
    const failed = [];
    try {
      const results = await invoke("probe_files", { paths: cleaned });
      for (const { path, pdf, error } of results) {
        const name = tabDisplayTitle(path);
        if (pdf) state.pdfList.push({ ...pdf, name });
        else failed.push(`${name}: ${error || t("No se pudo abrir el archivo.")}`);
      }
    } catch (error) {
      showToast(String(error), "err");
      return;
    }
    if (state.pdfActiveIdx >= state.pdfList.length) state.pdfActiveIdx = 0;
    renderPdfList();
    if (failed.length === 1) showToast(failed[0], "err");
    else if (failed.length) showToast(t("No se pudieron añadir {n} PDF. {error}", { n: failed.length, error: failed[0] }), "err");
  }

  function movePdf(i, delta) {
    const j = i + delta;
    if (j < 0 || j >= state.pdfList.length) return;
    const active = state.pdfList[state.pdfActiveIdx];
    [state.pdfList[i], state.pdfList[j]] = [state.pdfList[j], state.pdfList[i]];
    state.pdfActiveIdx = state.pdfList.indexOf(active);
    renderPdfList();
  }

  function setPdfOp(op) {
    state.pdfOp = op;
    document.querySelectorAll("#pdf-op-segmented .seg").forEach((b) => {
      b.classList.toggle("active", b.dataset.pdfop === op);
    });
    $("pdf-opt-merge").hidden = op !== "merge";
    $("pdf-opt-extract").hidden = op !== "extract";
    $("pdf-opt-rotate").hidden = op !== "rotate";
    renderPdfList();
  }

  function renderPdfList() {
    const empty = state.pdfList.length === 0;
    $("pdf-empty-spec").hidden = !empty;
    $("pdf-list").hidden = empty;
    $("pdf-clear-btn").disabled = empty || state.pdfBusy;

    const totalPages = state.pdfList.reduce((acc, p) => acc + p.pages, 0);
    $("pdf-total-pages").hidden = empty;
    $("pdf-total-pages").textContent = t("{n} pág.", { n: totalPages });

    const btn = $("pdf-run-btn");
    if (state.pdfOp === "merge") {
      btn.textContent = t("Unir PDFs");
      btn.disabled = state.pdfBusy || state.pdfList.length < 2;
    } else if (state.pdfOp === "extract") {
      btn.textContent = t("Extraer páginas");
      btn.disabled = state.pdfBusy || empty;
    } else {
      btn.textContent = t("Rotar {n}°", { n: state.pdfDeg });
      btn.disabled = state.pdfBusy || empty;
    }

    $("pdf-list").innerHTML = state.pdfList
      .map((item, idx) => {
        const act = idx === state.pdfActiveIdx ? " active-pdf" : "";
        const meta = `${t("{n} pág.", { n: item.pages })} · ${formatBytes(item.bytes)}${item.title ? ` · ${item.title}` : ""}`;
        return `
          <li class="queue-row${act}" data-pdf-idx="${idx}">
            <div class="row-thumb">PDF</div>
            <div class="row-main">
              <div class="row-name" title="${escapeHtml(item.path)}">${escapeHtml(item.name)}</div>
              <div class="row-meta mono">${escapeHtml(meta)}</div>
            </div>
            <div class="tag"><span class="tag-text">${t("{n} PÁG.", { n: item.pages })}</span></div>
            <div class="row-actions">
              <button class="icon-btn" data-pdf-up="${idx}" type="button" ${idx === 0 || state.pdfBusy ? "disabled" : ""}>${t("Subir")}</button>
              <button class="icon-btn" data-pdf-down="${idx}" type="button" ${idx === state.pdfList.length - 1 || state.pdfBusy ? "disabled" : ""}>${t("Bajar")}</button>
              <button class="icon-btn" data-pdf-rm="${idx}" type="button" ${state.pdfBusy ? "disabled" : ""}>${t("Quitar")}</button>
            </div>
          </li>`;
      })
      .join("");
  }

  function renderPdfResult() {
    const r = state.pdfResult;
    if (!r) return;
    $("pdf-res-tag").textContent = r.label();
    $("pdf-res-path").textContent = r.output;
    $("pdf-res-meta").textContent = `${t("{n} pág.", { n: r.pages })} · ${formatBytes(r.bytes)} · ${formatMs(r.elapsed_ms)}`;
  }

  async function runPdfAction() {
    if (state.pdfBusy || state.pdfList.length === 0) return;
    state.pdfBusy = true;
    renderPdfList();

    const explicitOut = $("pdf-output-path").value.trim() || null;
    try {
      let res;
      let label;
      if (state.pdfOp === "merge") {
        res = await invoke("pdf_merge_cmd", {
          paths: state.pdfList.map((p) => p.path),
          output: explicitOut,
        });
        label = () => t("UNIDO");
      } else if (state.pdfOp === "extract") {
        const src = state.pdfList[state.pdfActiveIdx] || state.pdfList[0];
        res = await invoke("pdf_extract_cmd", {
          path: src.path,
          pages: $("pdf-extract-pages").value.trim() || "todas",
          output: explicitOut,
        });
        label = () => t("EXTRAÍDO");
      } else {
        const src = state.pdfList[state.pdfActiveIdx] || state.pdfList[0];
        res = await invoke("pdf_rotate_cmd", {
          path: src.path,
          pages: $("pdf-rotate-pages").value.trim() || "todas",
          degrees: state.pdfDeg,
          output: explicitOut,
        });
        const deg = state.pdfDeg;
        label = () => t("ROTADO {n}°", { n: deg });
      }
      state.pdfLastOutput = res.output;
      state.pdfResult = { ...res, label };
      renderPdfResult();
      $("pdf-result-bar").hidden = false;
      if (state.view !== "pdf") showToast(t("PDF listo en {time}", { time: formatMs(res.elapsed_ms) }), "ok");
    } catch (err) {
      showToast(String(err), "err");
    } finally {
      state.pdfBusy = false;
      renderPdfList();
    }
  }

  // ========= ARRANQUE RAPIDO + CARGA PEREZOSA =========
  function renderAudioChips(targets) {
    $("audio-format-chips").innerHTML = (targets || ["mp3", "m4a", "wav", "flac", "ogg", "opus"])
      .map((fmt) => `<button class="chip ${fmt === state.audioFormat ? "active" : ""}" data-afmt="${fmt}" type="button">${fmt.toUpperCase()}</button>`)
      .join("");
    updateAudioBitrate();
  }

  function populateStaticCatalog(b) {
    // Un formato recordado puede no existir ya en esta versión
    const known = (key, list, fallback) => { if (list && !list.includes(state[key])) state[key] = fallback; };
    known("imageFormat", b.image_targets, "jpg");
    known("audioFormat", b.audio_targets, "mp3");
    known("dataFormat", b.data_targets, "json");
    known("docFormat", b.doc_targets, "html");
    known("videoPreset", b.video_presets.map((p) => p.id), "discord");
    $("sys-version-badge").textContent = `v${b.app_version}`;
    $("rail-status-text").textContent = t("{n} hilos CPU", { n: b.cpu_threads });
    $("image-format-chips").innerHTML = b.image_targets
      .map((fmt) => `<button class="chip ${fmt === state.imageFormat ? "active" : ""}" data-ifmt="${fmt}" type="button">${fmt.toUpperCase()}</button>`)
      .join("");
    $("video-preset-chips").innerHTML = b.video_presets
      .map((p) => `<button class="chip ${p.id === state.videoPreset ? "active" : ""}" data-vpreset="${p.id}" type="button">${escapeHtml(t(p.label))} · ${p.mb} MB</button>`)
      .join("");
    renderAudioChips(b.audio_targets);
    const dataTargets = b.data_targets || ["csv", "json", "tsv", "md", "html", "xlsx"];
    $("data-format-chips").innerHTML = dataTargets
      .map((fmt) => `<button class="chip ${fmt === state.dataFormat ? "active" : ""}" data-dfmt="${fmt}" type="button">${fmt.toUpperCase()}</button>`)
      .join("");
    const docTargets = b.doc_targets || ["html", "md", "txt"];
    $("doc-format-chips").innerHTML = docTargets
      .map((fmt) => `<button class="chip ${fmt === state.docFormat ? "active" : ""}" data-docfmt="${fmt}" type="button">${fmt.toUpperCase()}</button>`)
      .join("");
    updateImageOptions();
    renderEnvironment(b);
    renderFormats(b);
  }

  function kvHtml(rows) {
    return rows.map(([k, v]) => `<dt>${t(k)}</dt><dd class="mono">${escapeHtml(v)}</dd>`).join("");
  }

  function renderEnvironment(s) {
    $("sys-env-kv").innerHTML = kvHtml([
      ["Compilador", s.rust_version],
      ["Hilos lógicos", `${s.cpu_threads}`],
      ["Plataforma", `${s.os} / ${s.arch}`],
      ["Carpeta base", s.default_dir],
    ]);
  }

  function renderFormats(s) {
    const list = (formats) => formats.map((x) => x.toUpperCase()).join(" · ");
    $("sys-formats-kv").innerHTML = kvHtml([
      ["Imagen", list(s.image_targets)],
      ["Vídeo", list(s.video_formats)],
      ["Audio", list(s.audio_targets || [])],
      ["Datos", list(s.data_targets || [])],
      ["Documentos", list(s.doc_targets || [])],
      ["Límites de vídeo", s.video_presets.map((p) => `${t(p.label)} ${p.mb} MB`).join(" · ")],
    ].filter(([, v]) => v));
  }

  async function loadPlacesAndDrivesDeferred() {
    if (state.placesLoaded || !invoke) return;
    state.placesLoaded = true;
    try {
      const [pd, recent] = await Promise.all([
        invoke("load_places_and_drives"),
        invoke("load_recent_dirs").catch(() => []),
      ]);
      state.quickPlaces = pd.quick_dirs || [];
      state.drives = pd.drives || [];
      if (Array.isArray(recent) && recent.length) {
        state.recentDirs = recent;
      }
      renderPlacesAndDrives();
    } catch (_) {}
  }

  function renderPlacesAndDrives() {
    $("fx-places").innerHTML = state.quickPlaces
      .map((q) => `
        <button class="fx-place-btn" data-go-path="${escapeHtml(q.path)}" type="button" title="${escapeHtml(q.path)}">
          <span class="fx-place-name">${escapeHtml(t(q.label))}</span>
        </button>`)
      .join("");

    $("fx-drives").innerHTML = state.drives
      .map((d) => {
        const usedPct = d.total_bytes > 0 ? Math.min(100, Math.round(((d.total_bytes - d.free_bytes) / d.total_bytes) * 100)) : 0;
        const tip = d.total_bytes > 0 ? `${d.path} · ${t("{free} libres de {total}", { free: formatBytes(d.free_bytes), total: formatBytes(d.total_bytes) })}` : d.path;
        return `
          <button class="fx-place-btn" data-go-path="${escapeHtml(d.path)}" type="button" title="${escapeHtml(tip)}">
            <span class="fx-drive-letter">${escapeHtml(d.letter)}:</span>
            <span class="fx-place-name">${escapeHtml(d.label)}</span>
            ${d.total_bytes > 0 ? `<span class="fx-drive-bar"><i style="width:${usedPct}%"></i></span>` : ""}
          </button>`;
      })
      .join("");
    syncSidebarHighlights(activeTab().path);
  }

  async function loadSystemStatus() {
    if (!invoke) return;
    state.capabilitiesLoaded = true;
    try {
      state.system = await invoke("system_status");
      renderSystemStatus(state.system);
    } catch (err) {
      showToast(String(err), "err");
    }
  }

  function renderSystemStatus(s) {
    $("sys-version-badge").textContent = `v${s.app_version}`;
    $("rail-gpu-dot").className = `status-dot ${s.gpu_encoder ? "ok" : ""}`;
    $("rail-status-text").textContent = s.gpu_label ? s.gpu_label.replace(/ \(.*/, "") : t("{n} hilos CPU", { n: s.cpu_threads });
    $("ffmpeg-missing-banner").hidden = !!s.ffmpeg;
    $("audio-ffmpeg-banner").hidden = !!s.ffmpeg;
    if (s.audio_targets) renderAudioChips(s.audio_targets);

    renderEnvironment(s);
    renderFormats(s);
    $("sys-media-kv").innerHTML = kvHtml([
      ["GPU H.264", s.gpu_label || "CPU (libx264)"],
      ["FFmpeg", t(s.ffmpeg ? "Instalado" : "No instalado (solo vídeo y audio)")],
      ["Imagen", "zune-png · jpeg-encoder"],
      ["PDF", s.pdf_ready ? "hayro · lopdf" : t("No disponible")],
    ]);
  }

  // Los tres interruptores de Windows y la clave con que llegan del backend
  const WIN_SWITCHES = [
    ["win-context-menu", "context_menu"],
    ["win-desktop-shortcut", "desktop_shortcut"],
    ["win-quick-start", "quick_start"],
  ];

  function renderWindowsNote() {
    const s = state.winStatus;
    const dirty = !!s && WIN_SWITCHES.some(([id, key]) => $(id).checked !== !!s[key]);
    $("win-int-note").textContent = !s
      ? t("No disponible en esta compilación.")
      : dirty ? t("Cambios sin aplicar") : "";
    $("win-int-apply").classList.toggle("dirty", dirty);
  }

  function renderWindowsIntegration(status) {
    state.winStatus = status;
    for (const [id, key] of WIN_SWITCHES) {
      $(id).disabled = !status;
      $(id).checked = !!status?.[key];
    }
    $("win-int-apply").disabled = !status;
    renderWindowsNote();
  }

  async function loadWindowsIntegration() {
    try {
      renderWindowsIntegration(await invoke("windows_integration_status"));
    } catch (_) {
      renderWindowsIntegration(null);
    }
  }

  async function applyWindowsIntegration() {
    $("win-int-apply").disabled = true;
    try {
      renderWindowsIntegration(await invoke("windows_integration_apply", {
        contextMenu: $("win-context-menu").checked,
        desktopShortcut: $("win-desktop-shortcut").checked,
        quickStart: $("win-quick-start").checked,
        lang: state.lang,
      }));
      showToast(t("Integración con Windows aplicada"), "ok");
    } catch (err) {
      showToast(String(err), "err");
      await loadWindowsIntegration();
    }
  }

  function handleIncomingDrop(paths) {
    if (!Array.isArray(paths) || !paths.length) return;
    if (!state.uiMounted) {
      for (const p of paths) {
        if (!state.earlyDropQueue.some((x) => x.toLowerCase() === String(p).toLowerCase())) {
          state.earlyDropQueue.push(String(p));
        }
      }
      return;
    }
    const allPdf = paths.every((p) => String(p).toLowerCase().endsWith(".pdf"));
    if (state.view === "pdf" || allPdf) {
      setView("pdf");
      addPdfFiles(paths);
    } else {
      setView("convert");
      addFilesToQueue(paths);
    }
  }

  async function bootFast() {
    if (!invoke) return;
    const params = new URLSearchParams(location.search);
    if (state.viewerOnly) {
      $("shell").classList.add("viewer-only");
    }
    const b = await invoke("fast_boot_info");
    state.boot = b;
    state.shellIconBaseUrl = b.shell_icon_base_url || null;
    state.trayMode = !!b.tray_mode;
    state.muted = !!b.muted || params.get("muted") === "1";
    populateStaticCatalog(b);
    applyExplorerPrefs();
    updateTopbar();

    if (listen && b.window_label === "main") {
      listen("navaja-reveal-in-explorer", async ({ payload }) => {
        await revealFileInExplorerTab(payload || "");
      });
    }

    if (b.preloaded) {
      await listen("navaja-instance", async ({payload}) => {
        if (payload.open && payload.paths.length) {
          state.viewerOnly = true;
          $("shell").classList.add("viewer-only");
          try {
            await openInViewer(payload.paths[0]);
          } catch (error) {
            showToast(String(error));
          }
        } else if (payload.paths.length) {
          handleIncomingDrop(payload.paths);
        } else {
          setView("files");
        }
      });
    }
    const initial = b.initial_descriptor || params.get("path");
    const directory = initial ? null : loadTabDirectory(activeTab(), b.default_dir);
    const desc = initial ? await openInViewer(initial, true) : null;
    // Una WebView oculta en bandeja no recibe requestAnimationFrame.
    if (!b.preloaded && (!desc || desc.kind !== "image" || !state.viewerFrameVerified)) {
      await painted();
    }
    const early = b.native_panel ? await invoke("finish_startup") : {};
    if (!b.native_panel && !b.preloaded) await markTiming("entrada disponible");
    if (desc?.kind === "image" && state.viewerFrameVerified) {
      state.viewerFirstMarkSent = true;
      if (!early.photo) await markTiming("foto visible");
      await markTiming("se ve " + desc.name);
    }

    state.uiMounted = true;
    const buffered = [...(early.paths || []), ...(b.pending_early_drops || []), ...state.earlyDropQueue];
    state.earlyDropQueue = [];
    if (buffered.length) handleIncomingDrop(buffered);
    if (early.query != null) {
      setView("files");
      const input = $("fx-filter-input");
      activeTab().searchMode = true;
      $("fx-filter-box").dataset.mode = "deep";
      renderFilterHint();
      input.value = early.query;
      input.focus();
      input.setSelectionRange(early.start, early.end);
      input.dispatchEvent(new Event("input", { bubbles: true }));
    }
    if (b.preloaded) await invoke("resident_ready");
    if (directory) {
      await directory;
      await loadPlacesAndDrivesDeferred();
    }
    await markTiming(b.preloaded ? "precarga completa" : "todo montado");
  }

  // ========= MENÚ CONTEXTUAL =========
  function hideCtx() { $("fx-ctx").hidden = true; }
  function showCtx(x, y) {
    const menu = $("fx-ctx");
    const sel = getSelectedEntries(activeTab());
    const usable = {
      convert: sel.some(isConvertible),
      pdf: sel.some((e) => !e.is_dir && e.kind === "pdf"),
      "zip-extract": sel.length === 1 && !sel[0].is_dir && sel[0].ext === "zip",
      paste: state.cutPaths.size > 0,
      "new-folder": sel.length === 0,
    };
    menu.querySelectorAll("[data-ctx]").forEach((b) => { b.hidden = !(usable[b.dataset.ctx] ?? sel.length > 0); });
    menu.querySelectorAll(".ctx-sep").forEach((s) => { s.hidden = !sel.length; });
    menu.hidden = false;
    const mw = menu.offsetWidth || 210;
    const mh = menu.offsetHeight || 260;
    menu.style.left = `${Math.max(8, Math.min(x, window.innerWidth - mw - 8))}px`;
    menu.style.top = `${Math.max(8, Math.min(y, window.innerHeight - mh - 8))}px`;
  }

  // ========= EVENTOS =========
  function bindEvents() {
    $("brand-toggle").addEventListener("click", () => {
      state.collapsed = !state.collapsed;
      applyRailState();
    });

    document.querySelectorAll(".nav-item").forEach((btn) => {
      btn.addEventListener("click", () => setView(btn.dataset.view));
    });

    document.querySelectorAll("[data-theme-pick]").forEach((btn) => {
      btn.addEventListener("click", () => applyTheme(btn.dataset.themePick));
    });

    // Modal
    $("modal-cancel").addEventListener("click", () => closeModal(null));
    $("modal-backdrop").addEventListener("click", (e) => {
      if (e.target === $("modal-backdrop")) closeModal(null);
    });
    $("modal-form").addEventListener("submit", (e) => {
      e.preventDefault();
      closeModal($("modal-input").value);
    });

    // Archivos: Lugares y Unidades
    $("fx-places").addEventListener("click", (e) => {
      const btn = e.target.closest("[data-go-path]");
      if (btn) loadTabDirectory(activeTab(), btn.dataset.goPath);
    });
    $("fx-drives").addEventListener("click", (e) => {
      const btn = e.target.closest("[data-go-path]");
      if (btn) loadTabDirectory(activeTab(), btn.dataset.goPath);
    });

    // Archivos: Pestañas
    $("fx-tab-add").addEventListener("click", () => {
      const cur = activeTab();
      const nt = makeTab(cur.path || state.system?.default_dir || "");
      state.tabs.push(nt);
      state.activeTabId = nt.id;
      loadTabDirectory(nt, nt.path);
    });
    $("fx-tab-list").addEventListener("click", (e) => {
      const closeBtn = e.target.closest("[data-close-tab]");
      if (closeBtn) {
        closeTabById(Number(closeBtn.dataset.closeTab));
        return;
      }
      const tabEl = e.target.closest("[data-tab-id]");
      if (tabEl) {
        activeTab().scrollTop = $("fx-viewport").scrollTop;
        state.activeTabId = Number(tabEl.dataset.tabId);
        syncActiveTabUI();
      }
    });

    // Archivos: Navegación y Breadcrumbs
    $("fx-back-btn").addEventListener("click", () => {
      goHistory(-1);
    });
    $("fx-fwd-btn").addEventListener("click", () => {
      goHistory(1);
    });
    $("fx-up-btn").addEventListener("click", () => {
      const tab = activeTab();
      if (tab.parent) loadTabDirectory(tab, tab.parent);
    });
    $("fx-refresh-btn").addEventListener("click", () => {
      const tab = activeTab();
      loadTabDirectory(tab, tab.path, { pushHistory: false });
    });

    $("fx-breadcrumbs").addEventListener("click", (e) => {
      const cr = e.target.closest("[data-crumb]");
      if (cr) {
        e.stopPropagation();
        loadTabDirectory(activeTab(), cr.dataset.crumb);
      }
    });
    $("fx-path-box").addEventListener("click", (e) => {
      if (!e.target.closest("[data-crumb], #fx-lock-btn") && $("fx-path-form").hidden) {
        enterPathEdit();
      }
    });
    $("fx-path-input").addEventListener("blur", exitPathEdit);
    $("fx-path-form").addEventListener("submit", (e) => {
      e.preventDefault();
      const target = $("fx-path-input").value.trim();
      exitPathEdit();
      if (target) loadTabDirectory(activeTab(), target);
    });

    // Barra superior fija (34 px logicos)
    $("topbar-show-folder-btn").addEventListener("click", async () => {
      const filePath = state.viewerDesc?.path;
      if (!filePath) return;
      if (state.boot?.window_label && state.boot.window_label !== "main" && invoke) {
        await invoke("show_in_main_explorer", { path: filePath }).catch((err) => showToast(String(err), "err"));
      } else {
        await revealFileInExplorerTab(filePath);
      }
    });
    $("topbar-tools-btn").addEventListener("click", async () => {
      if (state.boot?.window_label && state.boot.window_label !== "main" && invoke) {
        await invoke("show_in_main_explorer", { path: "" }).catch((err) => showToast(String(err), "err"));
      } else {
        state.viewerOnly = false;
        $("shell").classList.remove("viewer-only");
        setView("files");
      }
    });
    $("topbar-new-viewer-btn").addEventListener("click", async () => {
      if (state.viewerDesc?.path && invoke) {
        try {
          await invoke("open_viewer_window", { path: state.viewerDesc.path });
        } catch (err) { showToast(String(err), "err"); }
      }
    });
    $("topbar-pin-btn").addEventListener("click", () => toggleAlwaysOnTop());
    $("topbar-fs-btn").addEventListener("click", async () => {
      if (invoke) {
        await invoke("toggle_fullscreen").catch((err) => showToast(String(err), "err"));
      }
    });
    $("topbar-tray-btn").addEventListener("click", async () => {
      if (!invoke) return;
      state.trayMode = await invoke("set_tray_mode", { enabled: !state.trayMode });
      updateTopbar();
      showToast(state.trayMode ? t("Bandeja activa: al cerrar, Navaja sigue en la bandeja") : t("Bandeja desactivada"));
    });
    $("topbar-help-btn").addEventListener("click", () => openShortcutsModal());

    // Conmutadores de barra inferior de Archivos
    $("fx-dirs-first-btn").addEventListener("click", toggleDirsFirst);
    $("fx-lock-btn").addEventListener("click", toggleViewLock);
    $("fx-color-icons-btn").addEventListener("click", toggleColorIcons);

    // Paleta «Ir a carpeta» (Ctrl+P)
    $("goto-backdrop").addEventListener("click", (e) => {
      if (e.target === $("goto-backdrop")) closeGoToPalette();
    });
    $("goto-input").addEventListener("input", (e) => {
      state.gotoIdx = 0;
      state.gotoItems = buildGoToCandidates(e.target.value);
      renderGoToList();
    });
    $("goto-input").addEventListener("keydown", (e) => {
      if (e.key === "Escape") { e.preventDefault(); closeGoToPalette(); return; }
      if (e.key === "ArrowDown") {
        e.preventDefault();
        if (state.gotoItems.length) {
          state.gotoIdx = (state.gotoIdx + 1) % state.gotoItems.length;
          renderGoToList();
        }
        return;
      }
      if (e.key === "ArrowUp") {
        e.preventDefault();
        if (state.gotoItems.length) {
          state.gotoIdx = (state.gotoIdx - 1 + state.gotoItems.length) % state.gotoItems.length;
          renderGoToList();
        }
        return;
      }
      if (e.key === "Enter") {
        e.preventDefault();
        confirmGoTo(e.ctrlKey || e.metaKey);
      }
    });
    $("goto-list").addEventListener("click", (e) => {
      const btn = e.target.closest("[data-goto-idx]");
      if (btn) confirmGoTo(e.ctrlKey || e.metaKey, Number(btn.dataset.gotoIdx));
    });

    // Modal de renombrado en lote (F2 > 1)
    $("br-cancel").addEventListener("click", closeBatchRenameModal);
    $("batch-rename-backdrop").addEventListener("click", (e) => {
      if (e.target === $("batch-rename-backdrop")) closeBatchRenameModal();
    });
    $("br-template").addEventListener("input", () => {
      clearTimeout(state.batchRenameTimer);
      state.batchRenameTimer = setTimeout(refreshBatchRenamePreview, 50);
    });
    $("br-tokens").addEventListener("click", (e) => {
      const chip = e.target.closest("[data-token]");
      if (!chip) return;
      const inp = $("br-template");
      const token = chip.dataset.token;
      const start = inp.selectionStart ?? inp.value.length;
      const end = inp.selectionEnd ?? inp.value.length;
      inp.setRangeText(token, start, end, "end");
      inp.focus();
      refreshBatchRenamePreview();
    });
    $("batch-rename-form").addEventListener("submit", (e) => {
      e.preventDefault();
      applyBatchRename();
    });

    // Hoja de atajos (F1)
    $("shortcuts-close").addEventListener("click", () => openShortcutsModal(false));
    $("shortcuts-backdrop").addEventListener("click", (e) => {
      if (e.target === $("shortcuts-backdrop")) openShortcutsModal(false);
    });

    // Archivos: Filtro instantáneo / Búsqueda recursiva paralela
    $("fx-search-mode-btn").addEventListener("click", () => {
      const tab = activeTab();
      tab.searchMode = !tab.searchMode;
      $("fx-filter-box").dataset.mode = tab.searchMode ? "deep" : "filter";
      renderFilterHint();
      $("fx-filter-input").focus();
      const query = $("fx-filter-input").value;
      if (tab.searchMode) {
        if (query.trim()) runDeepSearch(tab, query);
      } else {
        tab.filterQuery = query;
        loadTabDirectory(tab, tab.path, { pushHistory: false });
      }
    });

    $("fx-filter-input").addEventListener("input", (e) => {
      const tab = activeTab();
      const val = e.target.value;
      $("fx-filter-clear").hidden = !val && !tab.searchMode;
      if (tab.searchMode) {
        tab.searchQuery = val;
        clearTimeout(state.searchDebounce);
        state.searchDebounce = setTimeout(() => {
          if (tab.searchMode && val.trim() && (tab.path || state.boot?.default_dir)) {
            runDeepSearch(tab, val);
          }
        }, 120);
      } else {
        tab.filterQuery = val;
        applyLocalFilter(tab);
        renderFileCount();
        $("fx-viewport").scrollTop = 0;
        renderVirtualRows();
        updateSelectionUI();
      }
    });

    $("fx-filter-input").addEventListener("keydown", (e) => {
      if (e.key === "Enter") {
        const tab = activeTab();
        if (tab.searchMode) {
          e.preventDefault();
          runDeepSearch(tab, $("fx-filter-input").value);
          return;
        }
      }
      if (e.key === "Enter" || e.key === "ArrowDown") {
        // Del filtro a la lista sin soltar el teclado
        e.preventDefault();
        e.stopPropagation();
        $("fx-viewport").focus({ preventScroll: true });
        moveFocusTo(Math.max(0, activeTab().focus), false);
      } else if (e.key === "Escape") {
        e.stopPropagation();
        $("fx-filter-clear").click();
        $("fx-viewport").focus();
      }
    });

    $("fx-filter-clear").addEventListener("click", () => {
      const tab = activeTab();
      $("fx-filter-input").value = "";
      clearTimeout(state.searchDebounce);
      if (tab.searchMode) {
        tab.searchMode = false;
        tab.searchQuery = tab.filterQuery = "";
        loadTabDirectory(tab, tab.path, { pushHistory: false });
      } else {
        tab.filterQuery = "";
        applyLocalFilter(tab);
        syncActiveTabUI();
      }
    });

    // Archivos: Ordenación por cabecera
    $("fx-cols-head").addEventListener("click", (e) => {
      const btn = e.target.closest("[data-sort]");
      if (!btn) return;
      const sortKey = btn.dataset.sort;
      if (!SORT_KEYS.includes(sortKey)) return;
      const tab = activeTab();
      changeView({ sort: sortKey, sortDir: tab.sort === sortKey ? -tab.sortDir : 1 });
    });

    // Archivos: Virtual scroll + selección + doble clic + menú contextual
    $("fx-viewport").addEventListener("scroll", () => {
      activeTab().scrollTop = $("fx-viewport").scrollTop;
      renderVirtualRows();
    });

    // Archivos: Selección por recuadro (rubber band) + arrastre nativo hacia fuera (solo icono + nombre)
    const fxVp = $("fx-viewport");
    const fxRb = $("fx-rubberband");

    function updateRubberBandBox(rb) {
      const rect = fxVp.getBoundingClientRect();
      const left = Math.min(rb.startX, rb.curX);
      const right = Math.max(rb.startX, rb.curX);
      const topContent = Math.min(rb.startY, rb.curY);
      const botContent = Math.max(rb.startY, rb.curY);

      fxRb.hidden = false;
      fxRb.style.left = `${Math.max(0, left)}px`;
      fxRb.style.top = `${Math.max(0, topContent)}px`;
      fxRb.style.width = `${Math.max(1, Math.min(rect.width, right) - Math.max(0, left))}px`;
      fxRb.style.height = `${Math.max(1, botContent - Math.max(0, topContent))}px`;

      const tab = activeTab();
      const display = tab.displayItems?.length
        ? tab.displayItems
        : tab.filtered.map((entry, entryIdx) => ({ isGroup: false, entry, entryIdx }));
      const firstVis = Math.max(0, Math.floor(topContent / ROW_H));
      const lastVis = Math.min(display.length - 1, Math.floor(botContent / ROW_H));

      const hitPaths = new Set();
      let lastHitEntryIdx = -1;
      for (let v = firstVis; v <= lastVis; v++) {
        const it = display[v];
        if (!it || it.isGroup) continue;
        hitPaths.add(it.entry.full_path);
        lastHitEntryIdx = it.entryIdx;
      }

      if (rb.ctrl) {
        const next = new Set(rb.baseSelection);
        for (const p of hitPaths) {
          if (next.has(p)) next.delete(p);
          else next.add(p);
        }
        tab.selected = next;
      } else if (rb.shift) {
        const next = new Set(rb.baseSelection);
        for (const p of hitPaths) next.add(p);
        tab.selected = next;
      } else {
        tab.selected = hitPaths;
      }
      if (lastHitEntryIdx >= 0) tab.focus = lastHitEntryIdx;
      renderVirtualRows();
      updateSelectionUI();
    }

    function cancelRubberBand() {
      const rb = state.rubberBand;
      if (!rb) return;
      const tab = activeTab();
      if (rb.active) {
        tab.selected = new Set(rb.baseSelection);
        renderVirtualRows();
        updateSelectionUI();
      }
      fxRb.hidden = true;
      state.rubberBand = null;
    }

    fxVp.addEventListener("pointerdown", (e) => {
      state.suppressNextRowClick = false;
      if (e.button !== 0 || state.view !== "files") return;
      hideCtx();
      const handle = e.target.closest(".fx-drag-handle[data-drag-idx]");
      if (handle) {
        state.dragOutPending = {
          startX: e.clientX,
          startY: e.clientY,
          idx: Number(handle.dataset.dragIdx),
          started: false,
        };
        return;
      }
      if (e.target.closest(".fx-group-row")) return;
      const rect = fxVp.getBoundingClientRect();
      // Dejar intacta la barra de desplazamiento vertical
      if (e.clientX >= rect.right - 14) return;
      const tab = activeTab();
      const x = e.clientX - rect.left;
      const y = e.clientY - rect.top + fxVp.scrollTop;
      state.rubberBand = {
        startX: x,
        startY: y,
        curX: x,
        curY: y,
        active: false,
        baseSelection: new Set(tab.selected),
        ctrl: e.ctrlKey || e.metaKey,
        shift: e.shiftKey,
        pointerId: e.pointerId,
      };
    });

    window.addEventListener("pointermove", (e) => {
      const d = state.dragOutPending;
      if (d && !d.started) {
        if (Math.hypot(e.clientX - d.startX, e.clientY - d.startY) > 5) {
          d.started = true;
          state.dragOutPending = null;
          state.suppressNextRowClick = true;
          const tab = activeTab();
          const entry = tab.filtered[d.idx];
          if (entry && !tab.selected.has(entry.full_path)) {
            tab.selected.clear();
            tab.selected.add(entry.full_path);
            tab.focus = d.idx;
            tab.anchor = d.idx;
            renderVirtualRows();
            updateSelectionUI();
          }
          const paths = getSelectedEntries(tab).map((x) => x.full_path);
          if (paths.length && invoke) {
            invoke("start_drag_out", { paths }).catch(() => {});
          }
        }
        return;
      }

      const rb = state.rubberBand;
      if (!rb) return;
      const rect = fxVp.getBoundingClientRect();
      rb.curX = clamp(e.clientX - rect.left, 0, rect.width);
      rb.curY = Math.max(0, e.clientY - rect.top + fxVp.scrollTop);
      if (!rb.active && Math.hypot(rb.curX - rb.startX, rb.curY - rb.startY) > 4) {
        rb.active = true;
        try { fxVp.setPointerCapture(rb.pointerId); } catch (_) {}
      }
      if (rb.active) {
        updateRubberBandBox(rb);
      }
    });

    const finishExplorerPointer = () => {
      state.dragOutPending = null;
      const rb = state.rubberBand;
      if (!rb) return;
      if (rb.active) {
        state.suppressNextRowClick = true;
      }
      fxRb.hidden = true;
      state.rubberBand = null;
    };
    window.addEventListener("pointerup", finishExplorerPointer);
    window.addEventListener("pointercancel", finishExplorerPointer);

    // Clic en el hueco: quitar la selección
    fxVp.addEventListener("click", (e) => {
      if (state.suppressNextRowClick) { state.suppressNextRowClick = false; return; }
      if (e.target.closest(".fx-row, .fx-group-row") || e.ctrlKey || e.shiftKey || e.metaKey) return;
      if (activeTab().selected.size) clearSelection();
    });

    // Botón central: abrir carpeta en otra pestaña, o cerrar la pestaña
    fxVp.addEventListener("mousedown", (e) => { if (e.button === 1 && e.target.closest(".fx-row")) e.preventDefault(); });
    fxVp.addEventListener("auxclick", (e) => {
      const row = e.button === 1 && e.target.closest(".fx-row[data-idx]");
      const entry = row && activeTab().filtered[Number(row.dataset.idx)];
      if (entry?.is_dir) openInNewTab(entry.full_path);
    });
    $("fx-tab-list").addEventListener("auxclick", (e) => {
      const tabEl = e.button === 1 && e.target.closest("[data-tab-id]");
      if (tabEl) closeTabById(Number(tabEl.dataset.tabId));
    });

    $("fx-rows").addEventListener("click", (e) => {
      if (state.suppressNextRowClick) {
        state.suppressNextRowClick = false;
        return;
      }
      hideCtx();
      const row = e.target.closest(".fx-row[data-idx]");
      if (!row) return;
      const idx = Number(row.dataset.idx);
      const tab = activeTab();
      const entry = tab.filtered[idx];
      if (!entry) return;
      // Doble clic por e.detail: la fila se repinta entre los dos clics y Chromium no manda «dblclick»
      const second = e.detail === 2 && state.lastClickPath === entry.full_path;
      state.lastClickPath = entry.full_path;
      if (second && !e.shiftKey && !e.ctrlKey && !e.metaKey) {
        actionOpenEntry(entry);
        return;
      }

      if (e.shiftKey && tab.anchor >= 0) {
        const [a, b] = idx >= tab.anchor ? [tab.anchor, idx] : [idx, tab.anchor];
        if (!e.ctrlKey) tab.selected.clear();
        for (let i = a; i <= b; i++) tab.selected.add(tab.filtered[i].full_path);
      } else if (e.ctrlKey || e.metaKey) {
        if (tab.selected.has(entry.full_path)) tab.selected.delete(entry.full_path);
        else tab.selected.add(entry.full_path);
        tab.anchor = idx;
      } else {
        tab.selected.clear();
        tab.selected.add(entry.full_path);
        tab.anchor = idx;
      }
      tab.focus = idx;
      renderVirtualRows();
      updateSelectionUI();
    });

    fxVp.addEventListener("contextmenu", (e) => {
      e.preventDefault();
      const row = e.target.closest(".fx-row[data-idx]");
      if (!row && e.button !== 2) {
        // Tecla Menú o Mayús+F10: junto al archivo enfocado y con el foco dentro
        const at = (document.querySelector("#fx-rows .fx-row.focused") || fxVp).getBoundingClientRect();
        showCtx(at.left + 40, at.top + ROW_H);
        document.querySelector("#fx-ctx [data-ctx]:not([hidden])")?.focus();
        return;
      }
      if (!row) {
        clearSelection();
        showCtx(e.clientX, e.clientY);
        return;
      }
      const idx = Number(row.dataset.idx);
      const tab = activeTab();
      const entry = tab.filtered[idx];
      if (!entry) return;
      if (!tab.selected.has(entry.full_path)) {
        tab.selected.clear();
        tab.selected.add(entry.full_path);
        tab.anchor = idx;
      }
      tab.focus = idx;
      renderVirtualRows();
      updateSelectionUI();
      showCtx(e.clientX, e.clientY);
    });

    $("fx-ctx").addEventListener("click", async (e) => {
      const item = e.target.closest("[data-ctx]");
      if (!item) return;
      const act = item.dataset.ctx;
      hideCtx();
      const tab = activeTab();
      const focused = currentEntry(tab);
      if (act === "open") actionOpenEntry(focused);
      else if (act === "quicklook") { if (!state.quickLookOpen) toggleQuickLook(); }
      else if (act === "reveal") actionRevealEntry(focused);
      else if (act === "convert") sendSelectedToConvert();
      else if (act === "pdf") sendSelectedToPdf();
      else if (act === "zip-create") actionZipCreateSelected();
      else if (act === "zip-extract") actionZipExtractSelected();
      else if (act === "cut") actionCutSelected();
      else if (act === "paste") actionPasteCut();
      else if (act === "copy") actionCopySelected();
      else if (act === "copy-path") actionCopyPaths();
      else if (act === "new-folder") actionCreateFolder();
      else if (act === "duplicate") actionDuplicateSelected();
      else if (act === "rename") actionRenameSelected();
      else if (act === "trash") actionTrashSelected();
    });

    document.addEventListener("click", (e) => {
      if (!e.target.closest("#fx-ctx")) hideCtx();
    });

    // Botones de barra y panel de Archivos
    $("fx-new-folder-btn").addEventListener("click", actionCreateFolder);
    $("fx-rename-btn").addEventListener("click", actionRenameSelected);
    $("fx-trash-btn").addEventListener("click", actionTrashSelected);
    $("fx-quicklook-btn").addEventListener("click", toggleQuickLook);
    $("fx-send-convert-btn").addEventListener("click", sendSelectedToConvert);
    $("fx-send-pdf-btn").addEventListener("click", sendSelectedToPdf);
    $("fx-zip-create-btn").addEventListener("click", actionZipCreateSelected);
    $("fx-zip-extract-btn").addEventListener("click", actionZipExtractSelected);

    $("detail-open-btn").addEventListener("click", () => {
      const tab = activeTab();
      actionOpenEntry(currentEntry(tab));
    });
    $("detail-reveal-btn").addEventListener("click", () => {
      const tab = activeTab();
      actionRevealEntry(currentEntry(tab));
    });
    $("detail-send-convert").addEventListener("click", sendSelectedToConvert);
    $("detail-send-pdf").addEventListener("click", sendSelectedToPdf);
    $("detail-copy-btn").addEventListener("click", actionCopySelected);
    $("detail-trash-btn").addEventListener("click", actionTrashSelected);
    $("detail-hash-btn").addEventListener("click", async () => {
      const tab = activeTab();
      const entry = currentEntry(tab);
      if (!entry || entry.is_dir) return;
      try {
        const res = await invoke("hash_file", { path: entry.full_path });
        $("detail-hash-val").textContent = res.sha256;
        $("detail-hash-box").hidden = false;
        showToast(t("SHA-256 en {time}", { time: formatMs(res.elapsed_ms) }), "ok");
      } catch (err) {
        showToast(String(err), "err");
      }
    });

    // Convertir
    document.querySelectorAll("#mode-segmented .seg").forEach((btn) => {
      btn.addEventListener("click", () => {
        state.modePicked = btn.dataset.mode;
        setMode(btn.dataset.mode);
      });
    });
    $("image-format-chips").addEventListener("click", (e) => {
      const chip = e.target.closest("[data-ifmt]");
      if (!chip) return;
      state.imageFormat = chip.dataset.ifmt;
      document.querySelectorAll("#image-format-chips .chip").forEach((c) => c.classList.toggle("active", c === chip));
      updateImageOptions();
      renderQueue();
    });
    $("audio-format-chips").addEventListener("click", (e) => {
      const chip = e.target.closest("[data-afmt]");
      if (!chip) return;
      state.audioFormat = chip.dataset.afmt;
      document.querySelectorAll("#audio-format-chips .chip").forEach((c) => c.classList.toggle("active", c === chip));
      updateAudioBitrate();
      renderQueue();
    });
    $("audio-bitrate-segmented").addEventListener("click", (e) => {
      const btn = e.target.closest("[data-kbps]");
      if (!btn) return;
      state.audioBitrate = Number(btn.dataset.kbps);
      updateAudioBitrate();
    });
    $("data-format-chips").addEventListener("click", (e) => {
      const chip = e.target.closest("[data-dfmt]");
      if (!chip) return;
      state.dataFormat = chip.dataset.dfmt;
      document.querySelectorAll("#data-format-chips .chip").forEach((c) => c.classList.toggle("active", c === chip));
      renderQueue();
    });
    $("doc-format-chips").addEventListener("click", (e) => {
      const chip = e.target.closest("[data-docfmt]");
      if (!chip) return;
      state.docFormat = chip.dataset.docfmt;
      document.querySelectorAll("#doc-format-chips .chip").forEach((c) => c.classList.toggle("active", c === chip));
      renderQueue();
    });
    document.querySelectorAll("#zip-op-segmented .seg").forEach((btn) => {
      btn.addEventListener("click", () => {
        state.zipOp = btn.dataset.zipop;
        document.querySelectorAll("#zip-op-segmented .seg").forEach((b) => b.classList.toggle("active", b === btn));
        updateRunLabel();
        renderQueue();
      });
    });
    $("conv-copy-all-btn").addEventListener("click", async () => {
      if (!state.lastOutputs.length || !invoke) return;
      try {
        await invoke("copy_to_clipboard", { paths: state.lastOutputs });
        showToast(tn(state.lastOutputs.length, "{n} resultado copiado", "{n} resultados copiados"), "ok");
      } catch (err) {
        showToast(String(err), "err");
      }
    });
    $("conv-open-dir-btn").addEventListener("click", () => {
      invoke("reveal_file", { path: state.lastOutputs[0] }).catch((err) => showToast(String(err), "err"));
    });
    $("video-preset-chips").addEventListener("click", (e) => {
      const chip = e.target.closest("[data-vpreset]");
      if (!chip) return;
      state.videoPreset = chip.dataset.vpreset;
      $("vid-custom-mb").value = "";
      document.querySelectorAll("#video-preset-chips .chip").forEach((c) => c.classList.toggle("active", c === chip));
      renderQueue();
    });
    $("vid-custom-mb").addEventListener("input", () => {
      const hasCustom = $("vid-custom-mb").value.trim().length > 0;
      document.querySelectorAll("#video-preset-chips .chip").forEach((c) => {
        c.classList.toggle("active", !hasCustom && c.dataset.vpreset === state.videoPreset);
      });
      renderQueue();
    });
    document.querySelectorAll("#video-format-segmented .seg").forEach((btn) => {
      btn.addEventListener("click", () => {
        state.videoFormat = btn.dataset.vfmt;
        document.querySelectorAll("#video-format-segmented .seg").forEach((b) => b.classList.toggle("active", b === btn));
        renderQueue();
      });
    });
    $("img-quality").addEventListener("input", (e) => { $("img-quality-val").textContent = e.target.value; });
    $("add-path-form").addEventListener("submit", (e) => {
      e.preventDefault();
      const raw = $("add-path-input").value.trim();
      if (!raw) return;
      $("add-path-input").value = "";
      addFilesToQueue(splitPaths(raw));
    });
    $("clear-queue-btn").addEventListener("click", () => {
      if (state.busy) return;
      state.queue = [];
      state.lastOutputs = [];
      state.batchResult = null;
      state.modePicked = null;
      $("convert-progress-bar").hidden = true;
      renderQueue();
    });
    $("queue-list").addEventListener("click", async (e) => {
      const rm = e.target.closest("[data-remove-idx]");
      if (rm && !state.busy) { state.queue.splice(Number(rm.dataset.removeIdx), 1); renderQueue(); return; }
      const cp = e.target.closest("[data-copy-idx]");
      if (cp) {
        const item = state.queue[Number(cp.dataset.copyIdx)];
        if (item?.output) {
          await invoke("copy_to_clipboard", { paths: [item.output] })
            .then(() => showToast(t("Archivo copiado."), "ok"), (err) => showToast(String(err), "err"));
        }
        return;
      }
      const rv = e.target.closest("[data-reveal-idx]");
      if (rv) {
        const item = state.queue[Number(rv.dataset.revealIdx)];
        if (item?.output) invoke("reveal_file", { path: item.output }).catch((err) => showToast(String(err), "err"));
      }
    });
    $("run-action-btn").addEventListener("click", () => runActiveBatch());
    $("conv-retry-btn").addEventListener("click", () => runActiveBatch(failedItems()));
    $("conv-stop-btn").addEventListener("click", () => {
      state.stopBatch = true;
      $("conv-stop-btn").disabled = true;
      $("conv-stop-btn").textContent = t("Parando…");
    });
    // Tras cualquier ajuste: recordar y recontar lo pendiente
    for (const type of ["click", "input", "change"]) {
      document.querySelector("#view-convert .inspector").addEventListener(type, (e) => {
        if (e.target.closest("#run-action-btn")) return;
        saveConvertPrefs();
        updateRunLabel();
      });
    }
    $("queue-list").addEventListener("dblclick", (e) => {
      const row = e.target.closest("[data-queue-idx]");
      const item = row && !e.target.closest("button") && state.queue[Number(row.dataset.queueIdx)];
      if (item) openQueueItem(item);
    });

    // PDF
    $("pdf-add-form").addEventListener("submit", (e) => {
      e.preventDefault();
      const raw = $("pdf-add-input").value.trim();
      if (!raw) return;
      $("pdf-add-input").value = "";
      addPdfFiles(splitPaths(raw));
    });
    $("pdf-clear-btn").addEventListener("click", () => {
      if (state.pdfBusy) return;
      state.pdfList = [];
      state.pdfActiveIdx = 0;
      $("pdf-result-bar").hidden = true;
      renderPdfList();
    });
    document.querySelectorAll("#pdf-op-segmented .seg").forEach((b) => {
      b.addEventListener("click", () => setPdfOp(b.dataset.pdfop));
    });
    document.querySelectorAll("#pdf-deg-segmented .seg").forEach((b) => {
      b.addEventListener("click", () => {
        state.pdfDeg = Number(b.dataset.deg);
        document.querySelectorAll("#pdf-deg-segmented .seg").forEach((x) => x.classList.toggle("active", x === b));
        renderPdfList();
      });
    });
    $("pdf-list").addEventListener("click", (e) => {
      const up = e.target.closest("[data-pdf-up]");
      if (up) { movePdf(Number(up.dataset.pdfUp), -1); return; }
      const dn = e.target.closest("[data-pdf-down]");
      if (dn) { movePdf(Number(dn.dataset.pdfDown), 1); return; }
      const rm = e.target.closest("[data-pdf-rm]");
      if (rm) {
        const gone = Number(rm.dataset.pdfRm);
        state.pdfList.splice(gone, 1);
        if (gone < state.pdfActiveIdx) state.pdfActiveIdx--;
        state.pdfActiveIdx = Math.min(state.pdfActiveIdx, Math.max(0, state.pdfList.length - 1));
        renderPdfList();
        return;
      }
      const row = e.target.closest("[data-pdf-idx]");
      if (row) { state.pdfActiveIdx = Number(row.dataset.pdfIdx); renderPdfList(); }
    });
    $("pdf-run-btn").addEventListener("click", runPdfAction);
    $("pdf-res-copy").addEventListener("click", async () => {
      if (!state.pdfLastOutput) return;
      try {
        await invoke("copy_to_clipboard", { paths: [state.pdfLastOutput] });
        showToast(t("PDF copiado al portapapeles."), "ok");
      } catch (err) { showToast(String(err), "err"); }
    });
    $("pdf-res-reveal").addEventListener("click", () => {
      if (state.pdfLastOutput) invoke("reveal_file", { path: state.pdfLastOutput }).catch((err) => showToast(String(err), "err"));
    });

    // Sistema
    $("sys-refresh-btn").addEventListener("click", () => {
      loadSystemStatus();
      loadWindowsIntegration();
    });
    $("lang-segmented").addEventListener("click", (e) => {
      const btn = e.target.closest("[data-lang]");
      if (btn) setLanguage(btn.dataset.lang);
    });
    // Otra ventana de Navaja ha cambiado el idioma
    window.addEventListener("storage", (e) => {
      if (e.key === "navaja_lang") setLanguage(e.newValue, false);
      if (e.key === VIEWS_KEY) {
        state.views = readViews();
        if (activeTab().path) syncActiveTabUI({ preserveFilterInput: true });
      }
    });
    $("win-int-apply").addEventListener("click", applyWindowsIntegration);
    for (const [id] of WIN_SWITCHES) $(id).addEventListener("change", renderWindowsNote);
    $("sys-shortcuts-btn").addEventListener("click", () => openShortcutsModal(true));

    // ========= VISOR: EVENTOS DE FOTO, AUDIO Y VÍDEO =========
    const stageEl = $("viewer-stage");
    const vidEl = $("viewer-video");
    const audEl = $("viewer-audio");
    const tapeWrap = $("audio-tape-wrap");

    // Pausa mutua entre audio y vídeo + MediaSession
    audEl.addEventListener("play", () => {
      if (!vidEl.paused) vidEl.pause();
      startAudioRaf();
      updateAudioUi();
    });
    audEl.addEventListener("pause", () => {
      stopAudioRaf();
      updateAudioUi();
    });
    audEl.addEventListener("timeupdate", () => {
      if (state.view === "viewer" && state.viewerDesc?.kind === "audio" && !state.viewerAudio.rafId) {
        updateAudioUi();
      }
    });
    audEl.addEventListener("loadedmetadata", () => updateAudioUi());
    audEl.addEventListener("ended", () => {
      stopAudioRaf();
      updateAudioUi();
      if (state.viewerAudio.repeat === "one") {
        audEl.currentTime = 0;
        audEl.play().catch(() => {});
      } else {
        navigateViewerSibling(1, { fromEnded: true });
      }
    });

    vidEl.addEventListener("play", () => {
      if (!audEl.paused) audEl.pause();
      updateMediaSessionPosition(vidEl);
    });
    vidEl.addEventListener("pause", () => updateMediaSessionPosition(vidEl));
    vidEl.addEventListener("timeupdate", () => updateMediaSessionPosition(vidEl));

    // Controles de audio
    $("audio-play-btn").addEventListener("click", () => {
      if (audEl.paused) audEl.play().catch(() => {});
      else audEl.pause();
    });
    $("audio-prev-btn").addEventListener("click", () => navigateViewerSibling(-1, { wrap: true }));
    $("audio-next-btn").addEventListener("click", () => navigateViewerSibling(1, { wrap: true }));
    $("audio-shuffle-btn").addEventListener("click", () => {
      state.viewerAudio.shuffle = !state.viewerAudio.shuffle;
      updateAudioUi();
      showViewerHud(state.viewerAudio.shuffle ? t("Aleatorio activado") : t("Aleatorio desactivado"));
    });
    $("audio-repeat-btn").addEventListener("click", () => {
      const order = ["off", "all", "one"];
      const next = order[(order.indexOf(state.viewerAudio.repeat) + 1) % order.length];
      state.viewerAudio.repeat = next;
      updateAudioUi();
      showViewerHud(next === "one" ? t("Repetir pista") : next === "all" ? t("Repetir carpeta") : t("Sin repetición"));
    });
    $("audio-speed-btn").addEventListener("click", () => {
      const a = state.viewerAudio;
      a.speedIdx = (a.speedIdx + 1) % a.speeds.length;
      audEl.playbackRate = a.speeds[a.speedIdx];
      updateAudioUi();
      showViewerHud(t("Velocidad {n}×", { n: decimal(audEl.playbackRate) }));
    });
    $("audio-mute-btn").addEventListener("click", () => {
      audEl.muted = !audEl.muted;
      state.muted = audEl.muted;
      showViewerHud(audEl.muted ? t("Silenciado") : t("Audio activo"));
    });
    $("audio-vol-slider").addEventListener("input", (e) => {
      const v = Number(e.target.value);
      audEl.volume = clamp(v, 0, 1);
      if (v > 0 && audEl.muted) audEl.muted = false;
    });
    $("audio-queue-btn").addEventListener("click", () => toggleViewerQueue());

    // Cinta de forma de onda arrastrable bajo cabezal fijo
    tapeWrap.addEventListener("pointerdown", (e) => {
      if (e.button !== 0 || state.viewerDesc?.kind !== "audio") return;
      const a = state.viewerAudio;
      a.dragging = true;
      a.dragMoved = false;
      a.dragStartX = e.clientX;
      a.dragStartTime = audEl.currentTime || 0;
      tapeWrap.classList.add("dragging");
      tapeWrap.setPointerCapture(e.pointerId);
    });
    tapeWrap.addEventListener("pointermove", (e) => {
      const a = state.viewerAudio;
      if (!a.dragging) return;
      const dur = Number.isFinite(audEl.duration) && audEl.duration > 0 ? audEl.duration : 0;
      if (!dur) return;
      const dx = e.clientX - a.dragStartX;
      if (Math.abs(dx) > 3) a.dragMoved = true;
      const { totalW } = audioTapeMetrics();
      const dt = (-dx / totalW) * dur;
      audEl.currentTime = clamp(a.dragStartTime + dt, 0, dur);
      updateAudioUi();
    });
    const endTapeDrag = (e) => {
      const a = state.viewerAudio;
      if (!a.dragging) return;
      a.dragging = false;
      tapeWrap.classList.remove("dragging");
      if (!a.dragMoved && Number.isFinite(audEl.duration) && audEl.duration > 0) {
        const rect = tapeWrap.getBoundingClientRect();
        const clickDx = e.clientX - (rect.left + rect.width / 2);
        const { totalW } = audioTapeMetrics();
        const dt = (clickDx / totalW) * audEl.duration;
        audEl.currentTime = clamp((audEl.currentTime || 0) + dt, 0, audEl.duration);
        updateAudioUi();
      }
    };
    tapeWrap.addEventListener("pointerup", endTapeDrag);
    tapeWrap.addEventListener("pointercancel", endTapeDrag);

    // Cola desplegable (L)
    $("viewer-queue-close").addEventListener("click", () => toggleViewerQueue(false));
    $("viewer-queue-list").addEventListener("click", (e) => {
      const btn = e.target.closest("[data-vq-idx]");
      if (!btn) return;
      const idx = Number(btn.dataset.vqIdx);
      const item = state.viewerSiblings.items[idx];
      if (!item) return;
      state.viewerSiblings.index = idx;
      openInViewer(item.path).catch((err) => showToast(String(err), "err"));
    });

    // Barra inferior del visor (botones)
    $("vt-prev").addEventListener("click", () => navigateViewerSibling(-1));
    $("vt-next").addEventListener("click", () => navigateViewerSibling(1));
    $("vt-zoom-in").addEventListener("click", () => zoomPhotoAt(state.viewerPhoto.scale * 1.4));
    $("vt-zoom-out").addEventListener("click", () => zoomPhotoAt(state.viewerPhoto.scale / 1.4));
    $("vt-fit").addEventListener("click", () => { resetPhotoTransform(true); showViewerHud(t("Ajustar")); });
    $("vt-100").addEventListener("click", () => { zoomPhotoAt(1); showViewerHud("100%"); });
    $("vt-rotate").addEventListener("click", () => rotatePhotoView());
    $("vt-eyedropper").addEventListener("click", () => toggleEyedropper(false));
    $("vt-flip-h").addEventListener("click", flipPhotoView);
    $("vt-crop").addEventListener("click", startCrop);
    $("vt-edit").addEventListener("click", () => togglePhotoEdit());
    $("crop-apply").addEventListener("click", () => finishCrop(true));
    $("crop-cancel").addEventListener("click", () => finishCrop(false));
    $("vt-photo-save").addEventListener("click", savePhotoCopy);
    $("vt-frame-prev").addEventListener("click", () => stepVideoFrame(-1));
    $("vt-frame-next").addEventListener("click", () => stepVideoFrame(1));
    $("vt-vid-speed").addEventListener("click", () => {
      const v = state.viewerVideo;
      v.speedIdx = (v.speedIdx + 1) % v.speeds.length;
      vidEl.playbackRate = v.speeds[v.speedIdx];
      updateViewerToolbar();
      showViewerHud(t("Velocidad {n}×", { n: decimal(vidEl.playbackRate) }));
    });
    $("vt-vid-repeat").addEventListener("click", () => {
      state.viewerVideo.repeat = !state.viewerVideo.repeat;
      vidEl.loop = state.viewerVideo.repeat;
      updateViewerToolbar();
      showViewerHud(state.viewerVideo.repeat ? t("Repetir vídeo activado") : t("Repetir vídeo desactivado"));
    });
    $("vt-vid-queue").addEventListener("click", () => toggleViewerQueue());
    $("vt-focus").addEventListener("click", () => setViewerFocus(!state.viewerFocus));
    $("vt-trash").addEventListener("click", () => trashCurrentViewerItem());

    // Controles del Lector de PDF integrado
    $("vt-pdf-prev").addEventListener("click", () => renderPdfPage(state.viewerPdf.page - 1));
    $("vt-pdf-next").addEventListener("click", () => renderPdfPage(state.viewerPdf.page + 1));
    $("vt-pdf-page-input").addEventListener("change", (e) => {
      renderPdfPage(Number(e.target.value) || 1);
    });
    $("vt-pdf-page-input").addEventListener("keydown", (e) => {
      if (e.key === "Enter") {
        e.preventDefault();
        renderPdfPage(Number(e.target.value) || 1);
        e.target.blur();
      }
    });
    $("vt-pdf-zoom-in").addEventListener("click", () => setPdfZoom(state.viewerPdf.scale * 1.25));
    $("vt-pdf-zoom-out").addEventListener("click", () => setPdfZoom(state.viewerPdf.scale / 1.25));
    $("vt-pdf-fit").addEventListener("click", () => {
      state.viewerPdf.fitMode = true;
      applyPdfDisplaySize();
      schedulePdfSharpRerender();
      showViewerHud(t("PDF: ajustar"));
    });
    $("vt-pdf-100").addEventListener("click", () => {
      setPdfZoom(1.0);
      showViewerHud("PDF: 100%");
    });
    $("vt-pdf-theme").addEventListener("click", () => togglePdfTheme());
    $("vt-pdf-search").addEventListener("click", () => togglePdfSearch());
    $("vt-pdf-thumbs").addEventListener("click", () => togglePdfThumbs());
    $("vt-pdf-export").addEventListener("click", () => exportCurrentPdfPage());
    $("vt-pdf-edit").addEventListener("click", () => editCurrentPdfInTool());
    $("vt-pdf-copy-text").addEventListener("click", copyPdfPageText);
    $("vt-pdf-menu").addEventListener("click", () => $("vt-pdf-menu").hidePopover());

    // Firma: lienzo
    const signCanvas = $("sign-canvas");
    const signPoint = (e) => {
      const r = signCanvas.getBoundingClientRect();
      return {
        x: ((e.clientX - r.left) / r.width) * signCanvas.width,
        y: ((e.clientY - r.top) / r.height) * signCanvas.height,
      };
    };
    signCanvas.addEventListener("pointerdown", (e) => {
      if (e.button !== 0) return;
      e.preventDefault();
      const s = state.sign;
      s.active = { ink: s.ink, pen: s.pen, points: [signPoint(e)] };
      s.strokes.push(s.active);
      signCanvas.setPointerCapture(e.pointerId);
      redrawSignCanvas();
    });
    signCanvas.addEventListener("pointermove", (e) => {
      const stroke = state.sign.active;
      if (!stroke) return;
      const moves = e.getCoalescedEvents?.() || [];
      stroke.points.push(...(moves.length ? moves : [e]).map(signPoint));
      redrawSignCanvas();
    });
    const endSignStroke = () => { state.sign.active = null; };
    signCanvas.addEventListener("pointerup", endSignStroke);
    signCanvas.addEventListener("pointercancel", endSignStroke);
    $("sign-inks").addEventListener("click", (e) => {
      const btn = e.target.closest("[data-ink]");
      if (!btn) return;
      state.sign.ink = btn.dataset.ink;
      document.querySelectorAll("#sign-inks .sign-ink").forEach((b) => b.classList.toggle("active", b === btn));
    });
    $("sign-widths").addEventListener("click", (e) => {
      const btn = e.target.closest("[data-pen]");
      if (!btn) return;
      state.sign.pen = Number(btn.dataset.pen);
      document.querySelectorAll("#sign-widths .seg").forEach((b) => b.classList.toggle("active", b === btn));
    });
    $("sign-load").addEventListener("click", () => $("sign-file").click());
    $("sign-file").addEventListener("change", (e) => {
      loadSignImage(e.target.files[0]);
      e.target.value = "";
    });
    $("sign-remove-white").addEventListener("change", () => {
      prepareSignImage();
      redrawSignCanvas();
    });
    $("sign-clear").addEventListener("click", clearSignCanvas);
    $("sign-close").addEventListener("click", closeSignModal);
    $("sign-cancel").addEventListener("click", closeSignModal);
    $("sign-place").addEventListener("click", startSignPlacement);
    $("vt-pdf-sign").addEventListener("click", openSignModal);

    // Firma: colocación
    const signBox = $("pdf-sign-box");
    const endSignDrag = () => { state.sign.drag = null; };
    signBox.addEventListener("pointerdown", beginSignDrag);
    signBox.addEventListener("pointermove", moveSignDrag);
    signBox.addEventListener("pointerup", endSignDrag);
    signBox.addEventListener("pointercancel", endSignDrag);
    $("pdf-sign-save").addEventListener("click", saveSignedPdf);
    $("pdf-sign-cancel").addEventListener("click", endSignPlacement);
    $("pdf-thumbs-close").addEventListener("click", () => togglePdfThumbs(false));
    $("pdf-thumbs-list").addEventListener("click", (e) => {
      const btn = e.target.closest("[data-pdf-thumb]");
      if (btn) renderPdfPage(Number(btn.dataset.pdfThumb));
    });
    $("pdf-search-close").addEventListener("click", () => togglePdfSearch(false));
    $("pdf-search-prev").addEventListener("click", () => pdfSearchStep(-1));
    $("pdf-search-next").addEventListener("click", () => pdfSearchStep(1));
    $("pdf-search-input").addEventListener("keydown", (e) => {
      if (e.key === "Enter") {
        e.preventDefault();
        const val = e.target.value.trim();
        if (val && val === state.viewerPdf.searchQuery && state.viewerPdf.searchHits.length) {
          pdfSearchStep(e.shiftKey ? -1 : 1);
        } else {
          runPdfSearch(val);
        }
      } else if (e.key === "Escape") {
        e.preventDefault();
        togglePdfSearch(false);
      }
    });
    $("pdf-search-results").addEventListener("click", (e) => {
      const btn = e.target.closest("[data-pdf-hit]");
      if (!btn) return;
      const idx = Number(btn.dataset.pdfHit);
      const hit = state.viewerPdf.searchHits[idx];
      if (!hit) return;
      state.viewerPdf.searchIdx = idx;
      renderPdfSearchResults();
      renderPdfPage(hit.page);
    });
    $("pdf-canvas-wrap").addEventListener("wheel", (e) => {
      if (state.view !== "viewer" || state.viewerDesc?.kind !== "pdf") return;
      if (!e.ctrlKey) return;
      e.preventDefault();
      const factor = Math.exp(-e.deltaY * 0.002);
      setPdfZoom(state.viewerPdf.scale * factor, e.clientX, e.clientY);
    }, { passive: false });

    // Gestos de foto en #viewer-stage (rueda zoom hacia cursor hasta 128×, pan, cuentagotas, doble clic)
    stageEl.addEventListener("wheel", (e) => {
      if (state.view !== "viewer" || !state.viewerDesc || state.viewerDesc.cloud_only) return;
      if (e.target.closest("#viewer-queue-drawer")) return;
      if (state.viewerDesc.kind === "image") {
        e.preventDefault();
        const factor = Math.exp(-e.deltaY * 0.0018);
        zoomPhotoAt(state.viewerPhoto.scale * factor, e.clientX, e.clientY);
      } else if (state.viewerDesc.kind === "video") {
        e.preventDefault();
        const step = e.deltaY < 0 ? 5 : -5;
        const dur = Number.isFinite(vidEl.duration) ? vidEl.duration : Infinity;
        vidEl.currentTime = clamp((vidEl.currentTime || 0) + step, 0, dur);
        showViewerHud(`${step > 0 ? "+5 s" : "−5 s"} · ${formatClock(vidEl.currentTime)}`);
      }
    }, { passive: false });

    stageEl.addEventListener("pointerdown", (e) => {
      if (state.view !== "viewer" || state.viewerDesc?.kind !== "image" || e.button !== 0) return;
      if (e.target.closest("#viewer-queue-drawer, .viewer-float-bar")) return;
      const p = state.viewerPhoto;
      p.lastMouseX = e.clientX;
      p.lastMouseY = e.clientY;
      if (p.cropping) {
        e.preventDefault();
        beginCropDrag(e);
        return;
      }
      if (p.eyedropper) {
        e.preventDefault();
        pickAndCopyColorAt(e.clientX, e.clientY);
        return;
      }
      e.preventDefault();
      p.panning = true;
      p.panStartX = e.clientX;
      p.panStartY = e.clientY;
      p.panOriginX = p.panX;
      p.panOriginY = p.panY;
      stageEl.setPointerCapture(e.pointerId);
      applyPhotoTransform();
    });

    stageEl.addEventListener("pointermove", (e) => {
      if (state.view !== "viewer" || state.viewerDesc?.kind !== "image") return;
      const p = state.viewerPhoto;
      p.lastMouseX = e.clientX;
      p.lastMouseY = e.clientY;
      if (p.cropping) {
        moveCropDrag(e);
        return;
      }
      if (p.panning) {
        p.panX = p.panOriginX + (e.clientX - p.panStartX);
        p.panY = p.panOriginY + (e.clientY - p.panStartY);
        p.fitMode = false;
        applyPhotoTransform();
        return;
      }
      if (p.eyedropper) {
        const hit = screenToImagePixel(e.clientX, e.clientY);
        p.hoverPixel = hit;
        if (hit) samplePhotoPixel(hit.px, hit.py);
        if (p.scale >= 12) drawPixelGrid();
      }
    });

    const endPhotoPan = () => {
      const p = state.viewerPhoto;
      p.cropDrag = null;
      if (!p.panning) return;
      p.panning = false;
      applyPhotoTransform();
    };
    stageEl.addEventListener("pointerup", endPhotoPan);
    stageEl.addEventListener("pointercancel", endPhotoPan);

    stageEl.addEventListener("dblclick", (e) => {
      if (state.view !== "viewer" || state.viewerDesc?.kind !== "image" || state.viewerPhoto.eyedropper || state.viewerPhoto.cropping) return;
      if (e.target.closest("#viewer-queue-drawer, .viewer-float-bar")) return;
      const p = state.viewerPhoto;
      if (p.fitMode || Math.abs(p.scale - 1) > 0.05) {
        zoomPhotoAt(1, e.clientX, e.clientY);
        showViewerHud("100%");
      } else {
        resetPhotoTransform(false);
        showViewerHud(t("Ajustar"));
      }
    });

    // Gestos de vídeo: arrastrar horizontal para scrub, mantener pulsado para 2× temporal
    let videoPointerDown = false;
    vidEl.addEventListener("pointerdown", (e) => {
      if (e.button !== 0 || state.viewerDesc?.kind !== "video") return;
      const rect = vidEl.getBoundingClientRect();
      // Dejar intacta la barra nativa inferior del control <video>
      if (rect.bottom - e.clientY <= 54) return;
      const v = state.viewerVideo;
      videoPointerDown = true;
      v.scrubbing = false;
      v.holding2x = false;
      v.suppressClick = false;
      v.scrubStartX = e.clientX;
      v.scrubStartY = e.clientY;
      v.scrubStartTime = vidEl.currentTime || 0;
      clearTimeout(v.holdTimer);
      v.holdTimer = setTimeout(() => {
        if (!videoPointerDown || v.scrubbing) return;
        v.holding2x = true;
        v.preHoldRate = vidEl.playbackRate;
        vidEl.playbackRate = 2;
        if (vidEl.paused) vidEl.play().catch(() => {});
        showViewerHud(t("2× temporal"), true);
      }, 260);
    });

    vidEl.addEventListener("pointermove", (e) => {
      if (!videoPointerDown || state.viewerDesc?.kind !== "video") return;
      const v = state.viewerVideo;
      const dx = e.clientX - v.scrubStartX;
      const dy = e.clientY - v.scrubStartY;
      if (!v.scrubbing && !v.holding2x && Math.abs(dx) > 8 && Math.abs(dx) > Math.abs(dy)) {
        clearTimeout(v.holdTimer);
        v.scrubbing = true;
        try { vidEl.setPointerCapture(e.pointerId); } catch (_) {}
      }
      if (v.scrubbing && Number.isFinite(vidEl.duration) && vidEl.duration > 0) {
        const secPerPx = Math.max(vidEl.duration / Math.max(vidEl.clientWidth || 640, 360), 0.035);
        const target = clamp(v.scrubStartTime + dx * secPerPx, 0, vidEl.duration);
        vidEl.currentTime = target;
        const delta = target - v.scrubStartTime;
        showViewerHud(`${delta >= 0 ? "+" : "−"}${Math.abs(delta).toFixed(1)} s · ${formatClock(target)} / ${formatClock(vidEl.duration)}`, true);
      }
    });

    const endVideoGesture = () => {
      if (!videoPointerDown) return;
      videoPointerDown = false;
      const v = state.viewerVideo;
      clearTimeout(v.holdTimer);
      if (v.holding2x) {
        vidEl.playbackRate = v.preHoldRate || v.speeds[v.speedIdx];
        v.holding2x = false;
        v.suppressClick = true;
        hideViewerHud();
      }
      if (v.scrubbing) {
        v.scrubbing = false;
        v.suppressClick = true;
        showViewerHud(`${formatClock(vidEl.currentTime)} / ${formatClock(vidEl.duration)}`);
      }
    };
    vidEl.addEventListener("pointerup", endVideoGesture);
    vidEl.addEventListener("pointercancel", endVideoGesture);
    vidEl.addEventListener("click", (e) => {
      if (state.viewerVideo.suppressClick) {
        e.preventDefault();
        e.stopPropagation();
        state.viewerVideo.suppressClick = false;
      }
    }, true);

    // Atajos globales de teclado
    window.addEventListener("keydown", (e) => {
      if (e.key === "F1") {
        e.preventDefault();
        openShortcutsModal();
        return;
      }
      if (state.shortcutsOpen) {
        if (e.key === "Escape") { e.preventDefault(); openShortcutsModal(false); }
        return;
      }
      if (state.gotoOpen) {
        if (e.key === "Escape") { e.preventDefault(); closeGoToPalette(); }
        return;
      }
      if (!$("batch-rename-backdrop").hidden) {
        if (e.key === "Escape") { e.preventDefault(); closeBatchRenameModal(); }
        return;
      }
      if (!$("modal-backdrop").hidden) {
        if (e.key === "Escape") { e.preventDefault(); closeModal(null); }
        return;
      }
      if (!$("pdf-sign-backdrop").hidden) {
        if (e.key === "Escape") { e.preventDefault(); closeSignModal(); }
        return;
      }
      if ($("vt-pdf-menu").matches(":popover-open")) return; // Esc lo cierra el navegador
      if (state.rubberBand?.active && e.key === "Escape") {
        e.preventDefault();
        cancelRubberBand();
        return;
      }
      const inInput = ["INPUT", "TEXTAREA"].includes(document.activeElement?.tagName);
      // Con el foco del teclado en un botón, Intro y Espacio lo pulsan
      const onButton = [" ", "Enter"].includes(e.key) && !!document.activeElement?.matches("button:focus-visible");

      if (!$("fx-ctx").hidden) {
        if (e.key === "Escape") {
          e.preventDefault();
          hideCtx();
          $("fx-viewport").focus({ preventScroll: true });
        } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
          e.preventDefault();
          const items = [...document.querySelectorAll("#fx-ctx [data-ctx]:not([hidden])")];
          const at = items.indexOf(document.activeElement);
          items[(at + (e.key === "ArrowDown" ? 1 : at < 0 ? 0 : -1) + items.length) % items.length].focus();
        }
        return;
      }
      if (e.ctrlKey && e.key === "Enter" && (state.view === "convert" || state.view === "pdf")) {
        e.preventDefault();
        $(state.view === "convert" ? "run-action-btn" : "pdf-run-btn").click();
        return;
      }

      if (e.key === "F11") {
        e.preventDefault();
        if (invoke) invoke("toggle_fullscreen").catch(() => {});
        return;
      }

      if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "p") {
        e.preventDefault();
        openGoToPalette();
        return;
      }

      if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === "f") {
        e.preventDefault();
        if (state.view !== "files") setView("files");
        const tab = activeTab();
        tab.searchMode = true;
        $("fx-filter-box").dataset.mode = "deep";
        renderFilterHint();
        $("fx-filter-input").focus();
        return;
      }

      if (e.ctrlKey && !e.shiftKey && !e.altKey) {
        if (e.key === "1") { e.preventDefault(); setView("files"); return; }
        if (e.key === "2") { e.preventDefault(); setView("convert"); return; }
        if (e.key === "3") { e.preventDefault(); setView("pdf"); return; }
        if (e.key === "4") { e.preventDefault(); setView("system"); return; }
        if (e.key.toLowerCase() === "f" && state.view === "viewer" && state.viewerDesc?.kind === "pdf") {
          e.preventDefault();
          togglePdfSearch(true);
          return;
        }
      }

      // Atajos del Visor (Foto / Audio / Vídeo / PDF)
      if (state.view === "viewer" && !inInput && !e.ctrlKey && !e.altKey && !e.metaKey) {
        const kind = state.viewerDesc?.kind;
        const keyLow = e.key.toLowerCase();

        if (keyLow === "p") {
          e.preventDefault();
          toggleAlwaysOnTop();
          return;
        }

        if (state.viewerPhoto.cropping) {
          if (e.key === "Enter" || e.key === "Escape") {
            e.preventDefault();
            finishCrop(e.key === "Enter");
            return;
          }
          // Nada de cambiar de foto ni borrarla con un recorte a medias
          if (["ArrowLeft", "ArrowRight", "Delete"].includes(e.key)) return;
        }

        if (e.key === "Escape") {
          if (state.sign.placing) { e.preventDefault(); endSignPlacement(); return; }
          if (kind === "pdf" && state.viewerPdf.searchOpen) { e.preventDefault(); togglePdfSearch(false); return; }
          if (state.viewerPhoto.eyedropper) { e.preventDefault(); toggleEyedropper(false); return; }
          if (state.viewerFocus) { e.preventDefault(); setViewerFocus(false); return; }
          if (kind === "image" && state.viewerPhoto.editing) { e.preventDefault(); togglePhotoEdit(false); return; }
          if (state.viewerQueueOpen) { e.preventDefault(); toggleViewerQueue(false); return; }
          return;
        }

        if (kind === "pdf") {
          if (e.key === "ArrowLeft" || e.key === "PageUp") {
            e.preventDefault();
            renderPdfPage(state.viewerPdf.page - 1);
            return;
          }
          if (e.key === "ArrowRight" || e.key === "PageDown") {
            e.preventDefault();
            renderPdfPage(state.viewerPdf.page + 1);
            return;
          }
          if (e.key === "+" || e.key === "=") {
            e.preventDefault();
            setPdfZoom(state.viewerPdf.scale * 1.25);
            return;
          }
          if (e.key === "-" || e.key === "_") {
            e.preventDefault();
            setPdfZoom(state.viewerPdf.scale / 1.25);
            return;
          }
          if (e.key === "0") {
            e.preventDefault();
            state.viewerPdf.fitMode = true;
            applyPdfDisplaySize();
            schedulePdfSharpRerender();
            showViewerHud(t("PDF: ajustar"));
            return;
          }
          if (e.key === "1") {
            e.preventDefault();
            setPdfZoom(1.0);
            showViewerHud("PDF: 100%");
            return;
          }
          if (keyLow === "t") {
            e.preventDefault();
            togglePdfTheme();
            return;
          }
          if (keyLow === "f") {
            e.preventDefault();
            setViewerFocus(!state.viewerFocus);
            return;
          }
          return;
        }
        if (e.key === "ArrowLeft") {
          e.preventDefault();
          navigateViewerSibling(-1);
          return;
        }
        if (e.key === "ArrowRight") {
          e.preventDefault();
          navigateViewerSibling(1);
          return;
        }
        if (e.key === "Delete") {
          e.preventDefault();
          trashCurrentViewerItem();
          return;
        }
        if (keyLow === "f") {
          e.preventDefault();
          setViewerFocus(!state.viewerFocus);
          return;
        }

        if (kind === "image") {
          if (e.key === "+" || e.key === "=") {
            e.preventDefault();
            zoomPhotoAt(state.viewerPhoto.scale * 1.4);
            showViewerHud(`${Math.round(state.viewerPhoto.scale * 100)}%`);
            return;
          }
          if (e.key === "-" || e.key === "_") {
            e.preventDefault();
            zoomPhotoAt(state.viewerPhoto.scale / 1.4);
            showViewerHud(`${Math.round(state.viewerPhoto.scale * 100)}%`);
            return;
          }
          if (e.key === "0") {
            e.preventDefault();
            resetPhotoTransform(true);
            showViewerHud(t("Ajustar"));
            return;
          }
          if (e.key === "1") {
            e.preventDefault();
            zoomPhotoAt(1);
            showViewerHud("100%");
            return;
          }
          if (keyLow === "r") {
            e.preventDefault();
            rotatePhotoView();
            return;
          }
          if (keyLow === "c") {
            e.preventDefault();
            toggleEyedropper(true);
            return;
          }
        } else if (kind === "audio") {
          if (e.key === " " || keyLow === "k") {
            e.preventDefault();
            if (audEl.paused) audEl.play().catch(() => {});
            else audEl.pause();
            return;
          }
          if (keyLow === "l") { e.preventDefault(); toggleViewerQueue(); return; }
          if (keyLow === "m") { e.preventDefault(); $("audio-mute-btn").click(); return; }
          if (keyLow === "r") { e.preventDefault(); $("audio-repeat-btn").click(); return; }
          if (keyLow === "s") { e.preventDefault(); $("audio-shuffle-btn").click(); return; }
          if (e.key === "[" || e.key === "]") {
            e.preventDefault();
            const a = state.viewerAudio;
            a.speedIdx = clamp(a.speedIdx + (e.key === "]" ? 1 : -1), 0, a.speeds.length - 1);
            audEl.playbackRate = a.speeds[a.speedIdx];
            updateAudioUi();
            showViewerHud(t("Velocidad {n}×", { n: decimal(audEl.playbackRate) }));
            return;
          }
        } else if (kind === "video") {
          if (e.key === " " || keyLow === "k") {
            e.preventDefault();
            if (vidEl.paused) vidEl.play().catch(() => {});
            else vidEl.pause();
            return;
          }
          if (e.key === ",") { e.preventDefault(); stepVideoFrame(-1); return; }
          if (e.key === ".") { e.preventDefault(); stepVideoFrame(1); return; }
          if (keyLow === "l") { e.preventDefault(); toggleViewerQueue(); return; }
          if (keyLow === "r") { e.preventDefault(); $("vt-vid-repeat").click(); return; }
          if (keyLow === "m") {
            e.preventDefault();
            vidEl.muted = !vidEl.muted;
            state.muted = vidEl.muted;
            showViewerHud(vidEl.muted ? t("Silenciado") : t("Sonido activo"));
            return;
          }
          if (e.key === "[" || e.key === "]") {
            e.preventDefault();
            const v = state.viewerVideo;
            v.speedIdx = clamp(v.speedIdx + (e.key === "]" ? 1 : -1), 0, v.speeds.length - 1);
            vidEl.playbackRate = v.speeds[v.speedIdx];
            updateViewerToolbar();
            showViewerHud(t("Velocidad {n}×", { n: decimal(vidEl.playbackRate) }));
            return;
          }
        }
        return;
      }

      if (state.view !== "files") return;

      if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === "t") {
        e.preventDefault();
        reopenClosedTab();
        return;
      }
      if (e.ctrlKey && !e.shiftKey && e.key.toLowerCase() === "t") {
        e.preventDefault();
        $("fx-tab-add").click();
        return;
      }
      if (e.ctrlKey && e.key.toLowerCase() === "w") {
        e.preventDefault();
        closeTabById(state.activeTabId);
        return;
      }
      if (e.ctrlKey && e.key.toLowerCase() === "l") {
        e.preventDefault();
        enterPathEdit();
        return;
      }
      if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === "f") {
        e.preventDefault();
        const tab = activeTab();
        tab.searchMode = true;
        $("fx-filter-box").dataset.mode = "deep";
        renderFilterHint();
        $("fx-filter-input").focus();
        $("fx-filter-input").select();
        return;
      }
      if (e.ctrlKey && !e.shiftKey && e.key.toLowerCase() === "f") {
        e.preventDefault();
        const tab = activeTab();
        if (tab.searchMode) {
          tab.searchMode = false;
          tab.filterQuery = $("fx-filter-input").value;
          loadTabDirectory(tab, tab.path, { pushHistory: false });
        }
        $("fx-filter-box").dataset.mode = "filter";
        renderFilterHint();
        $("fx-filter-input").focus();
        $("fx-filter-input").select();
        return;
      }

      if (inInput || onButton) return;

      const tab = activeTab();
      if (e.key === " " && state.typeAhead && performance.now() - state.typeAheadAt < 900) {
        e.preventDefault();
        typeAhead(" ");
        return;
      }
      if (e.key === "Escape") {
        if (tab.selected.size) clearSelection();
        else if (state.cutPaths.size) setCutPaths([]);
        return;
      }
      if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "x") { e.preventDefault(); actionCutSelected(); return; }
      if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "v") { e.preventDefault(); actionPasteCut(); return; }
      if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === "c") { e.preventDefault(); actionCopyPaths(); return; }
      if (e.altKey && e.key === "ArrowLeft") { e.preventDefault(); $("fx-back-btn").click(); return; }
      if (e.altKey && e.key === "ArrowRight") { e.preventDefault(); $("fx-fwd-btn").click(); return; }
      if (e.altKey && e.key === "ArrowUp") { e.preventDefault(); $("fx-up-btn").click(); return; }
      if (e.key === "F5") { e.preventDefault(); $("fx-refresh-btn").click(); return; }
      if (e.key === "F2") { e.preventDefault(); actionRenameSelected(); return; }
      if (e.key === "Delete") { e.preventDefault(); actionTrashSelected(); return; }
      if (e.key === " ") { e.preventDefault(); toggleQuickLook(); return; }
      if (e.ctrlKey && e.key.toLowerCase() === "c") { e.preventDefault(); actionCopySelected(); return; }
      if (e.ctrlKey && e.key.toLowerCase() === "d") { e.preventDefault(); actionDuplicateSelected(); return; }
      if (e.ctrlKey && !e.shiftKey && e.key.toLowerCase() === "z") { e.preventDefault(); actionUndoLast(); return; }
      if (e.ctrlKey && e.key.toLowerCase() === "a") {
        e.preventDefault();
        tab.selected = new Set(tab.filtered.map((x) => x.full_path));
        renderVirtualRows();
        updateSelectionUI();
        return;
      }
      if (e.key === "Backspace" && tab.parent) { e.preventDefault(); loadTabDirectory(tab, tab.parent); return; }
      if (e.key === "Enter" && currentEntry(tab)) {
        e.preventDefault();
        const entry = currentEntry(tab);
        if (e.ctrlKey && entry.is_dir) openInNewTab(entry.full_path);
        else actionOpenEntry(entry);
        return;
      }
      const pageRows = Math.max(1, Math.floor($("fx-viewport").clientHeight / ROW_H) - 1);
      const last = tab.filtered.length - 1;
      const target = {
        ArrowDown: tab.focus < 0 ? 0 : tab.focus + 1,
        ArrowUp: tab.focus < 0 ? 0 : tab.focus - 1,
        PageDown: Math.max(0, tab.focus) + pageRows,
        PageUp: tab.focus - pageRows,
        Home: 0,
        End: last,
      }[e.key];
      if (target != null) {
        e.preventDefault();
        moveFocusTo(target, e.shiftKey);
        return;
      }
      if (e.key.length === 1 && e.key !== " " && !e.ctrlKey && !e.altKey && !e.metaKey) typeAhead(e.key);
    });

    // Redimensionar ventana / stage -> recalcular filas virtualizadas y visor
    const handleViewerLayout = () => {
      if (state.view !== "viewer") return;
      if (state.viewerDesc?.kind === "image") {
        if (state.viewerPhoto.fitMode) resetPhotoTransform(false);
        else applyPhotoTransform();
      } else if (state.viewerDesc?.kind === "audio") {
        drawAudioWaveform();
      } else if (state.viewerDesc?.kind === "pdf" && state.viewerPdf.fitMode) {
        applyPdfDisplaySize();
      }
    };
    // Al volver a Navaja, la carpeta refleja lo que haya cambiado fuera
    window.addEventListener("focus", refreshSilently);
    window.addEventListener("resize", () => {
      if (state.view === "files") renderVirtualRows();
      else handleViewerLayout();
    });
    if (typeof ResizeObserver === "function") {
      const ro = new ResizeObserver(handleViewerLayout);
      ro.observe(stageEl);
      ro.observe(tapeWrap);
    }

    // Drag & Drop nativo de Tauri v2 (con soporte de arrastre temprano deduplicado)
    if (listen) {
      listen("tauri://drag-enter", () => {
        state.earlyDragActive = true;
        if (state.view === "convert") $("drop-overlay").hidden = false;
      });
      listen("tauri://drag-leave", () => {
        state.earlyDragActive = false;
        $("drop-overlay").hidden = true;
      });
      listen("navaja-native-drop", (event) => {
        state.earlyDragActive = false;
        $("drop-overlay").hidden = true;
        handleIncomingDrop(event?.payload);
      });
    }
  }

  window.__navaja = {
    state,
    setView,
    openInViewer,
    handleIncomingDrop,
    navigateViewerSibling,
    zoomPhotoAt,
    resetPhotoTransform,
    rotatePhotoView,
    toggleEyedropper,
    flipPhotoView,
    startCrop,
    finishCrop,
    savePhotoCopy,
    copyPdfPageText,
    openSignModal,
    startSignPlacement,
    saveSignedPdf,
    setMode,
    setLanguage,
    t,
    setViewerFocus,
    toggleViewerQueue,
    stepVideoFrame,
    renderPdfPage,
    setPdfZoom,
    togglePdfTheme,
    togglePdfThumbs,
    togglePhotoEdit,
    runPdfSearch,
    exportCurrentPdfPage,
    openGoToPalette,
    closeGoToPalette,
    openShortcutsModal,
    openBatchRenameModal,
    applyBatchRename,
    actionDuplicateSelected,
    actionUndoLast,
    reopenClosedTab,
    toggleAlwaysOnTop,
    toggleDirsFirst,
    toggleColorIcons,
    revealFileInExplorerTab,
    runDeepSearch: (q) => runDeepSearch(activeTab(), q),
    invoke: (cmd, args) => invoke(cmd, args),
  };

  applyTheme(state.theme);
  applyRailState();
  applyExplorerPrefs();
  bindEvents();
  loadConvertPrefs();
  renderQueue();
  if (state.lang !== "es") applyLanguage();
  bootFast();
})();
