// UI messages. Chinese source strings are stable keys; interpolation uses {0}, {1}, …
export const translations: Record<string, { en: string; es: string }> = {
  "搜索应用或页面": { en: "Search apps or pages", es: "Buscar aplicaciones o páginas" },
  "区域截图与标注": { en: "Capture and annotate", es: "Capturar y anotar" },
  "录制屏幕区域": { en: "Record a region", es: "Grabar una región" },
  "算式计算与历史记录": { en: "Expressions and history", es: "Cálculos e historial" },
  "倒计时与定时提醒": { en: "Timers and alarms", es: "Temporizadores y alarmas" },
  "拾取屏幕颜色": { en: "Sample screen colors", es: "Tomar colores de pantalla" },
  "自由绘制与导出": { en: "Sketch and export", es: "Dibujar y exportar" },
  "查找占用空间的文件": { en: "Find large files", es: "Buscar archivos grandes" },
  "查看容量与清理磁盘": { en: "Storage and cleanup", es: "Espacio y limpieza" },
  "移动鼠标即可唤醒": { en: "Move mouse to wake", es: "Mover el ratón para activar" },
  "有 {0} 个同名项目": {"en": "{0} name conflicts", "es": "{0} conflictos de nombres"},
  "目标文件夹": {"en": "Destination folder", "es": "Carpeta de destino"},
  "保留两者会为新项目自动改名。替换会覆盖目标文件。": {"en": "Keep both renames incoming items. Replace overwrites destination files.", "es": "Conservar ambos cambia el nombre de los elementos entrantes. Reemplazar sobrescribe los archivos de destino."},
  "同名文件夹会合并，目标中独有的内容会保留。": {"en": "Matching folders will merge. Items unique to the destination will stay.", "es": "Se combinarán las carpetas del mismo nombre y se conservarán los elementos exclusivos del destino."},
  "类型不同的项目不能替换，批量替换时将保留原选择。": {"en": "Replace all leaves your choice unchanged for mismatched types.", "es": "Reemplazar todo mantiene tu elección para los tipos incompatibles."},
  "跳过的项目将留在原位置。": {"en": "Skipped items stay in their original location.", "es": "Los elementos omitidos se quedarán en su ubicación original."},
  "批量处理": {"en": "Apply to all", "es": "Aplicar a todos"},
  "全部保留两者": {"en": "Keep both for all", "es": "Conservar ambos en todos"},
  "全部跳过": {"en": "Skip all", "es": "Omitir todo"},
  "保留两者": {"en": "Keep both", "es": "Conservar ambos"},
  "跳过": {"en": "Skip", "es": "Omitir"},
  "确认替换并粘贴": {"en": "Replace and paste", "es": "Reemplazar y pegar"},
  "确认粘贴": {"en": "Paste", "es": "Pegar"},
  "传入": {"en": "Incoming", "es": "Entrante"},
  "目标已有": {"en": "Existing", "es": "Existente"},
  "正在粘贴…": {"en": "Pasting…", "es": "Pegando…"},
  "粘贴 {0} 项": {"en": "Paste {0} items", "es": "Pegar {0} elementos"},
  "已写入 {0} 项": {"en": "{0} written", "es": "{0} escritos"},
  "副本 {0}": {"en": "{0} copies", "es": "{0} copias"},
  "替换 {0}": {"en": "{0} replaced", "es": "{0} reemplazados"},
  "跳过 {0}": {"en": "{0} skipped", "es": "{0} omitidos"},
  "项目已在此文件夹中": {"en": "Items are already in this folder", "es": "Los elementos ya están en esta carpeta"},
  "粘贴到此文件夹": {"en": "Paste into this folder", "es": "Pegar en esta carpeta"},
  "粘贴期间文件发生变化，请重新粘贴": {"en": "Files changed during the paste. Paste again.", "es": "Los archivos cambiaron durante la operación. Vuelve a pegar."},
  "事项详情": {"en": "Task details", "es": "Detalles de la tarea"},
  "待完成": {"en": "Pending", "es": "Pendiente"},
  "新增标签": {"en": "New tag", "es": "Nueva etiqueta"},
  "查看图片": {"en": "View image", "es": "Ver imagen"},
  "适应窗口": {"en": "Fit to window", "es": "Ajustar a la ventana"},
  "复制图片": {"en": "Copy image", "es": "Copiar imagen"},
  "暂无内容": {"en": "Nothing to preview", "es": "Sin contenido"},
  "加粗": {"en": "Bold", "es": "Negrita"},
  "斜体": {"en": "Italic", "es": "Cursiva"},
  "标题": {"en": "Heading", "es": "Título"},
  "代码": {"en": "Code", "es": "Código"},
  "无序列表": {"en": "Bulleted list", "es": "Lista con viñetas"},
  "引用": {"en": "Quote", "es": "Cita"},
  "大文件": {"en": "Large files", "es": "Archivos grandes"},
  "扫描大文件": {"en": "Scan for large files", "es": "Buscar archivos grandes"},
  "正在扫描大文件…": {"en": "Scanning for large files…", "es": "Buscando archivos grandes…"},
  "大文件可能包含个人资料，请逐项核对。删除后无法恢复。": {"en": "Review each file for personal data. Deletion is permanent.", "es": "Revisa los archivos por si contienen datos personales. La eliminación es permanente."},
  "按大小列出常见压缩包、视频、ISO 和 MSI 安装包，跳过系统、隐藏和链接目录。": {"en": "Find common archives, videos, ISO images and MSI installers by size. Skips system, hidden and linked folders.", "es": "Busca archivos comprimidos, vídeos, imágenes ISO e instaladores MSI por tamaño. Omite carpetas del sistema, ocultas y enlazadas."},
  "远程分支及标签新增 {0} 项，更新 {1} 项": {"en": "Remote branches and tags · {0} new, {1} updated", "es": "Ramas remotas y etiquetas · {0} nuevas, {1} actualizadas"},
  "已获取的远程分支和标签均无变化": {"en": "Fetched branches and tags are up to date", "es": "Las ramas y etiquetas obtenidas están al día"},
  "请检查 Git 凭据和仓库访问权限": {"en": "Check Git credentials and repository access", "es": "Comprueba las credenciales de Git y el acceso al repositorio"},
  "请检查网络、代理和远程地址": {"en": "Check the connection, proxy and remote URL", "es": "Comprueba la conexión, el proxy y la URL remota"},
  "远程引用被占用或冲突，请检查后重试": {"en": "Remote ref locked or conflicting. Check and retry.", "es": "Referencia remota bloqueada o en conflicto. Revisa y vuelve a intentarlo."},
  "获取失败，请检查远程配置和仓库权限": {"en": "Fetch failed. Check remote settings and permissions.", "es": "Error de descarga. Comprueba la configuración y los permisos del repositorio remoto."},
  "项目没有可获取的远程仓库": {"en": "No remote repositories available to fetch", "es": "No hay repositorios remotos disponibles"},
  "管理常用项目": { en: "Manage favorites", es: "Gestionar favoritos" },
  "最多选择 3 个项目，按勾选顺序显示": { en: "Choose up to 3 projects, in display order.", es: "Selecciona hasta 3 proyectos en el orden deseado." },
  "跟随最近打开": { en: "Use recent projects", es: "Usar proyectos recientes" },
  "快速打开": { en: "Quick open", es: "Apertura rápida" },
  "切换外观": { en: "Switch theme", es: "Cambiar tema" },
  "搜索项目、工具或页面": { en: "Search projects, tools or pages", es: "Buscar proyectos, herramientas o páginas" },
  "已有同名本地分支": { en: "Local branch already exists", es: "Ya existe una rama local con este nombre" },
  "当前分支": { en: "Current branch", es: "Rama actual" },
  "获取远程更新失败：{0}": { en: "Fetch failed: {0}", es: "Error al obtener cambios: {0}" },
  "刚刚": { en: "Just now", es: "Ahora" },
  "{0} 分钟前": { en: "{0} min ago", es: "Hace {0} min" },
  "{0} 小时前": { en: "{0} h ago", es: "Hace {0} h" },
  "项目名称": { en: "Project name", es: "Nombre del proyecto" },
  "最近打开": { en: "Last opened", es: "Última apertura" },
  "管理": { en: "Manage", es: "Gestionar" },
  "快捷操作": { en: "Actions", es: "Acciones" },
  "全部项目": { en: "All projects", es: "Todos los proyectos" },
  "常用项目": { en: "Favorites", es: "Favoritos" },
  "系统状态": { en: "System status", es: "Estado del sistema" },
  "磁盘": { en: "Disk", es: "Disco" },
  "系统盘占用": { en: "System drive usage", es: "Uso del disco del sistema" },
  "文件夹收藏": { en: "Favorite folders", es: "Carpetas favoritas" },
  "收藏当前文件夹": { en: "Favorite current folder", es: "Añadir carpeta actual a favoritos" },
  "收藏文件夹": { en: "Favorite folder", es: "Añadir carpeta a favoritos" },
  "取消收藏": { en: "Remove from favorites", es: "Quitar de favoritos" },
  "管理收藏": { en: "Manage favorites", es: "Organizar favoritos" },
  "收藏名称": { en: "Favorite name", es: "Nombre del favorito" },
  "请输入收藏名称": { en: "Enter a name for this favorite", es: "Escribe un nombre para el favorito" },
  "暂无收藏的文件夹": { en: "No favorite folders", es: "No hay carpetas favoritas" },
  "上移": { en: "Move up", es: "Subir" },
  "下移": { en: "Move down", es: "Bajar" },
  "修改名称或移除收藏不会更改磁盘上的文件夹。": { en: "Renaming or removing a favorite leaves the folder on disk unchanged.", es: "Cambiar el nombre o quitar un favorito no modifica la carpeta en el disco." },
  "无法保存文件夹收藏": { en: "Could not save favorite folders", es: "No se pudieron guardar las carpetas favoritas" },
  "项目管理": { en: "Projects", es: "Proyectos" },
  "搜索项目名称或路径": { en: "Search by project name or path", es: "Buscar por nombre o ruta del proyecto" },
  "试试其他项目名称或路径": { en: "Try another project name or path", es: "Prueba con otro nombre o ruta del proyecto" },
  "添加项目": { en: "Add project", es: "Añadir proyecto" },
  "移除项目": { en: "Remove project", es: "Quitar proyecto" },
  "项目已移除": { en: "Project removed", es: "Proyecto eliminado de la lista" },
  "当前项目尚未保存，确定离开吗？": { en: "This project has unsaved changes. Leave anyway?", es: "Hay cambios sin guardar en este proyecto. ¿Salir de todos modos?" },
  "绑定“{0}”后，可在该电脑上管理项目。": { en: "Link “{0}” to manage projects on that computer.", es: "Vincula «{0}» para administrar proyectos en ese equipo." },
  "选择外部编辑器": { en: "Choose an external editor", es: "Seleccionar un editor externo" },
  "历史记录": { en: "History", es: "Historial" },
  "最近访问": { en: "Recently visited", es: "Visitas recientes" },
  "搜索历史记录": { en: "Search history", es: "Buscar en el historial" },
  "暂无历史记录": { en: "No history yet", es: "Aún no hay historial" },
  "没有匹配的历史记录": { en: "No matching history", es: "No hay coincidencias" },
  "删除记录：{0}": { en: "Remove from history: {0}", es: "Eliminar del historial: {0}" },
  "清空历史记录": { en: "Clear history", es: "Borrar historial" },
  "清空全部浏览历史？新标签页和地址栏中的历史推荐也会移除，书签会保留。": { en: "Clear all browsing history? This also removes suggestions on new tabs and in the address bar. Bookmarks will be kept.", es: "¿Borrar todo el historial? También se quitarán las sugerencias de las pestañas nuevas y la barra de direcciones. Se conservarán los marcadores." },
  "无法保存历史记录的更改": { en: "Could not save changes to browsing history", es: "No se pudieron guardar los cambios del historial" },
  "显示系统状态栏": { en: "Show system status bar", es: "Mostrar barra de estado" },
  "在窗口底部显示 CPU、内存、系统盘占用、可用的温度数据和网速。关闭后停止采样。": { en: "Show CPU, memory, system drive usage, available temperature readings and network speeds below the workspace. Turn off to stop sampling.", es: "Muestra CPU, memoria, uso del disco del sistema, temperatura disponible y velocidad de red al pie de la ventana. Al desactivarlo, se detiene el muestreo." },
  "内存": { en: "RAM", es: "RAM" },
  "CPU 占用": { en: "CPU usage", es: "Uso de CPU" },
  "内存占用": { en: "Memory usage", es: "Uso de memoria" },
  "CPU 温度": { en: "CPU temp.", es: "Temp. CPU" },
  "优先显示 CPU 封装温度，其次显示最高核心温度": { en: "CPU package temperature or the hottest CPU core if unavailable", es: "Temperatura del paquete de la CPU o, si no está disponible, del núcleo más caliente" },
  "上传": { en: "Upload", es: "Subida" },
  "此电脑": { en: "This PC", es: "Este equipo" },
  "本地磁盘": { en: "Local disk", es: "Disco local" },
  "可移动磁盘": { en: "Removable disk", es: "Disco extraíble" },
  "网络驱动器": { en: "Network drive", es: "Unidad de red" },
  "光盘驱动器": { en: "Optical drive", es: "Unidad óptica" },
  "驱动器": { en: "Drive", es: "Unidad" },
  "文件系统": { en: "File system", es: "Sistema de archivos" },
  "没有符合筛选条件的驱动器": { en: "No drives match the filter", es: "Ninguna unidad coincide con el filtro" },
  "没有可用的驱动器": { en: "No drives available", es: "No hay unidades disponibles" },
  "切换驱动器": { en: "Switch drive", es: "Cambiar de unidad" },
  "当前位置": { en: "Current location", es: "Ubicación actual" },
  "正在读取驱动器…": { en: "Reading drives…", es: "Leyendo unidades…" },
  "无法读取驱动器：{0}": { en: "Could not read drives: {0}", es: "No se pudieron leer las unidades: {0}" },
  "打开位置": { en: "Opening location", es: "Ubicación de apertura" },
  "无法保存默认打开位置": { en: "Could not save the default opening location", es: "No se pudo guardar la ubicación de apertura predeterminada" },
  "详情": { en: "Details", es: "Detalles" },
  "笔记详情": { en: "Note details", es: "Detalles de la nota" },
  "新增笔记": { en: "New note", es: "Nueva nota" },
  "编辑笔记": { en: "Edit note", es: "Editar nota" },
  "丢弃尚未保存的笔记修改？": { en: "Discard unsaved changes to this note?", es: "¿Descartar los cambios sin guardar de esta nota?" },
  "笔记内容需要在 1～2000 个字符之间": { en: "Notes must be between 1 and 2000 characters", es: "Las notas deben tener entre 1 y 2000 caracteres" },
  "笔记不存在或已被删除": { en: "This note has been deleted or is unavailable", es: "Esta nota se ha eliminado o no está disponible" },
  "在内置编辑器中打开": { en: "Open in the built-in editor", es: "Abrir en el editor integrado" },
  "打开": { en: "Open", es: "Abrir" },
  "外部编辑器": { en: "External editor", es: "Editor externo" },
  "配置编辑器": { en: "Set up editor", es: "Configurar editor" },
  "用外部编辑器打开": { en: "Open in the external editor", es: "Abrir en el editor externo" },
  "配置外部编辑器": { en: "Set up the external editor", es: "Configurar el editor externo" },
  "请先配置外部编辑器": { en: "Set up the external editor first", es: "Configura primero el editor externo" },
  "外部编辑器（选填）": { en: "External editor (optional)", es: "Editor externo (opcional)" },
  "选择外部编辑器的程序路径": { en: "Select the external editor application", es: "Selecciona la aplicación del editor externo" },
  "请先在「功能显示」中启用代码编辑器": { en: "Enable Code editor in Feature visibility first", es: "Activa Editor de código en Visibilidad de funciones" },
  "代码编辑器": { en: "Code editor", es: "Editor de código" },
  "本地项目编辑": { en: "Local project editing", es: "Edición de proyectos locales" },
  "编辑器侧栏": { en: "Editor sidebar", es: "Barra lateral del editor" },
  "已打开的文件": { en: "Open files", es: "Archivos abiertos" },
  "项目文件": { en: "Project files", es: "Archivos del proyecto" },
  "新建文件": { en: "New file", es: "Nuevo archivo" },
  "多选": { en: "Multi-select", es: "Selección múltiple" },
  "刷新文件树": { en: "Refresh file tree", es: "Actualizar árbol de archivos" },
  "从磁盘重新读取": { en: "Reload from disk", es: "Volver a leer del disco" },
  "添加项目文件夹": { en: "Add project folders", es: "Añadir carpetas de proyecto" },
  "添加文件夹开始编辑": { en: "Add a folder to start editing", es: "Añade una carpeta para empezar a editar" },
  "关闭项目 {0}": { en: "Close project {0}", es: "Cerrar el proyecto {0}" },
  "在 {0} 中新建文件": { en: "New file in {0}", es: "Nuevo archivo en {0}" },
  "从文件树选择文件": { en: "Choose a file from the tree", es: "Elige un archivo del árbol" },
  "项目内的相对路径": { en: "Path relative to the project folder", es: "Ruta relativa a la carpeta del proyecto" },
  "创建": { en: "Create", es: "Crear" },
  "编辑 {0}": { en: "Edit {0}", es: "Editar {0}" },
  "正在加载编辑器…": { en: "Loading editor…", es: "Cargando editor…" },
  "无法加载编辑器：{0}": { en: "Could not load the editor: {0}", es: "No se pudo cargar el editor: {0}" },
  "正在打开文件…": { en: "Opening file…", es: "Abriendo archivo…" },
  "无法打开项目文件夹：{0}": { en: "Could not open project folder: {0}", es: "No se pudo abrir la carpeta del proyecto: {0}" },
  "无法打开文件：{0}": { en: "Could not open file: {0}", es: "No se pudo abrir el archivo: {0}" },
  "无法创建文件：{0}": { en: "Could not create file: {0}", es: "No se pudo crear el archivo: {0}" },
  "无法保存 {0}：{1}": { en: "Could not save {0}: {1}", es: "No se pudo guardar {0}: {1}" },
  "文件已保存": { en: "File saved", es: "Archivo guardado" },
  "未保存的修改": { en: "Unsaved changes", es: "Cambios sin guardar" },
  "丢弃修改": { en: "Discard changes", es: "Descartar cambios" },
  "丢弃项目“{0}”中未保存的修改？": { en: "Discard unsaved changes in project “{0}”?", es: "¿Descartar los cambios sin guardar del proyecto «{0}»?" },
  "丢弃“{0}”中未保存的修改？": { en: "Discard unsaved changes in “{0}”?", es: "¿Descartar los cambios sin guardar en «{0}»?" },
  "重新读取“{0}”并丢弃草稿？": { en: "Reload “{0}” and discard the draft?", es: "¿Recargar «{0}» y descartar el borrador?" },
  "行 {0}，列 {1}": { en: "Ln {0}, Col {1}", es: "Lín. {0}, col. {1}" },
  "查找": { en: "Find", es: "Buscar" },
  "替换": { en: "Replace", es: "Reemplazar" },
  "下一个匹配": { en: "Next match", es: "Siguiente coincidencia" },
  "上一个匹配": { en: "Previous match", es: "Coincidencia anterior" },
  "选择全部匹配": { en: "Select all matches", es: "Seleccionar todas las coincidencias" },
  "全部替换": { en: "Replace all", es: "Reemplazar todo" },
  "区分大小写": { en: "Match case", es: "Distinguir mayúsculas" },
  "正则表达式": { en: "Regular expression", es: "Expresión regular" },
  "全字匹配": { en: "Whole word", es: "Palabra completa" },
  "转到行": { en: "Go to line", es: "Ir a la línea" },
  "语法高亮加载失败": { en: "Could not load syntax highlighting", es: "No se pudo cargar el resaltado de sintaxis" },
  "请选择项目文件夹": { en: "Choose a project folder", es: "Elige una carpeta de proyecto" },
  "请输入项目内的相对路径": { en: "Enter a path relative to the project folder", es: "Escribe una ruta relativa a la carpeta del proyecto" },
  "路径超出项目文件夹": { en: "The path is outside the project folder", es: "La ruta está fuera de la carpeta del proyecto" },
  "项目路径不是 UTF-8 文本": { en: "The project path is not UTF-8", es: "La ruta del proyecto no está codificada en UTF-8" },
  "请选择文本文件": { en: "Choose a text file", es: "Elige un archivo de texto" },
  "文件超过 2 MiB，无法在编辑器中打开或保存": { en: "The editor supports files of up to 2 MiB", es: "El editor admite archivos de hasta 2 MiB" },
  "此文件不是受支持的 UTF-8 文本": { en: "This file is not supported UTF-8 text", es: "El archivo no es texto UTF-8 compatible" },
  "磁盘上的文件已更改。当前草稿已保留": { en: "The file changed on disk. Your draft was kept", es: "El archivo cambió en el disco. Se conservó tu borrador" },
  "文件为只读": { en: "The file is read-only", es: "El archivo es de solo lectura" },
  "文件管理": { en: "Files", es: "Archivos" },
  "编辑路径": { en: "Edit path", es: "Editar ruta" },
  "{0} 可用，共 {1}": { en: "{0} free of {1}", es: "{0} disponibles de {1}" },
  "全选": { en: "Select all", es: "Seleccionar todo" },
  "共 {0} 项": { en: "{0} items", es: "{0} elementos" },
  "另有 {0} 项": { en: "and {0} more", es: "y {0} más" },
  "双击打开，右键查看更多操作": { en: "Double-click to open, right-click for more", es: "Doble clic para abrir, clic derecho para más opciones" },
  "本机文件": { en: "Local files", es: "Archivos locales" },
  "浏览器": { en: "Browser", es: "Navegador" },
  "网页标签": { en: "Web tabs", es: "Pestañas web" },
  "文件夹标签": { en: "Folder tabs", es: "Pestañas de carpetas" },
  "新建文件夹标签": { en: "New folder tab", es: "Nueva pestaña de carpeta" },
  "标签页": { en: "Tabs", es: "Pestañas" },
  "新建标签页": { en: "Add tab", es: "Añadir pestaña" },
  "新标签页": { en: "New tab", es: "Nueva pestaña" },
  "关闭{0}": { en: "Close {0}", es: "Cerrar {0}" },
  "用系统打开当前文件夹": { en: "Open in system file manager", es: "Abrir en el gestor del sistema" },
  "文件夹路径": { en: "Folder path", es: "Ruta de la carpeta" },
  "刷新": { en: "Refresh", es: "Actualizar" },
  "输入绝对路径": { en: "Enter an absolute path", es: "Escribe una ruta absoluta" },
  "前往": { en: "Go", es: "Ir" },
  "按名称筛选": { en: "Filter by name", es: "Filtrar por nombre" },
  "用户目录": { en: "Home folder", es: "Carpeta personal" },
  "请输入有效的文件名": { en: "Enter a valid file name", es: "Escribe un nombre de archivo válido" },
  "打开本地文件": { en: "Open local file", es: "Abrir archivo local" },
  "任务中心": {"en":"Task center","es":"Centro de tareas"},
  "后台运行": {"en":"Run in background","es":"Ejecutar en segundo plano"},
  "{0} 项进行中": {"en":"{0} running","es":"{0} en curso"},
  "进行中": {"en":"In progress","es":"En curso"},
  "失败": {"en":"Failed","es":"Error"},
  "任务进度": {"en":"Task progress","es":"Progreso de la tarea"},
  "暂无任务": {"en":"No tasks yet","es":"Todavía no hay tareas"},
  "有 {0} 项处理失败": {"en":"{0} items failed","es":"No se pudieron procesar {0} elementos"},
  "{0} / {1} 个项目": {"en":"{0} / {1} items","es":"{0} / {1} elementos"},
  "批量重命名": {"en":"Batch rename","es":"Renombrar en lote"},
  "新名称不能重复": {"en":"New names must be unique","es":"Los nombres nuevos deben ser únicos"},
  "取消选择": {"en":"Clear selection","es":"Borrar selección"},
  "将选中的 {0} 项移入回收站？": {"en":"Move the {0} selected items to the Recycle Bin?","es":"¿Mover los {0} elementos seleccionados a la Papelera?"},
  "移入回收站": {"en":"Move to Recycle Bin","es":"Mover a la Papelera"},
  "无法将项目移入回收站": {"en":"Could not move the item to the Recycle Bin","es":"No se pudo mover el elemento a la Papelera"},
  "内置应用": {"en":"Built-in apps","es":"Aplicaciones integradas"},
  "系统应用": {"en":"System apps","es":"Aplicaciones del sistema"},
  "搜索应用": {"en":"Search apps","es":"Buscar aplicaciones"},
  "没有符合条件的应用": {"en":"No matching apps","es":"No hay aplicaciones que coincidan"},
  "管理 Windows 应用": {"en":"Manage Windows apps","es":"Administrar aplicaciones de Windows"},
  "无法读取系统应用：{0}": {"en":"Could not load system apps: {0}","es":"No se pudieron cargar las aplicaciones del sistema: {0}"},
  "系统应用管理仅支持 Windows": {"en":"System app management is available on Windows","es":"La gestión de aplicaciones del sistema está disponible en Windows"},
  "正在读取系统应用…": {"en":"Loading system apps…","es":"Cargando aplicaciones del sistema…"},
  "在系统设置管理": {"en":"Manage in system settings","es":"Administrar en la configuración del sistema"},
  "受保护": {"en":"Protected","es":"Protegida"},
  "卸载": {"en":"Uninstall","es":"Desinstalar"},
  "启动 {0} 的卸载程序？": {"en":"Start the uninstaller for {0}?","es":"¿Iniciar el desinstalador de {0}?"},
  "已启动卸载程序": {"en":"Uninstaller started","es":"Se inició el desinstalador"},
  "返回应用列表": {"en":"Back to apps","es":"Volver a aplicaciones"},
  "‹ 应用": {"en":"‹ Apps","es":"‹ Aplicaciones"},
  "无法找到此系统应用": {"en":"Could not find this system app","es":"No se encontró esta aplicación del sistema"},
  "此应用没有打开入口": {"en":"This app has no launch entry","es":"Esta aplicación no tiene acceso de inicio"},
  "使用系统选择器": { en: "Use system picker", es: "Usar el selector del sistema" },
  "用系统选择文件夹": { en: "Choose folder with system picker", es: "Elegir carpeta con el selector del sistema" },
  "选择文件夹": { en: "Choose folder", es: "Elegir carpeta" },
  "选择此文件夹": { en: "Choose this folder", es: "Elegir esta carpeta" },
  "确认选择": { en: "Confirm selection", es: "Confirmar selección" },
  "文件列表": { en: "File list", es: "Lista de archivos" },
  "文件名": { en: "File name", es: "Nombre del archivo" },
  "文件类型": { en: "File type", es: "Tipo de archivo" },
  "用系统打开": { en: "Open with system", es: "Abrir con el sistema" },
  "预览": { en: "Preview", es: "Vista previa" },
  "正在读取预览…": { en: "Loading preview…", es: "Cargando vista previa…" },
  "无法预览文件：{0}": { en: "Could not preview the file: {0}", es: "No se pudo mostrar el archivo: {0}" },
  "当前仅显示文件的部分内容": { en: "The preview shows only part of this file", es: "La vista previa solo muestra parte de este archivo" },
  "此文件没有可显示的内容": { en: "There is no content to display", es: "No hay contenido para mostrar" },
  "请选择要预览的文件": { en: "Select a file to preview", es: "Selecciona un archivo para previsualizar" },
  "文件过大，请用系统应用打开": { en: "This file is too large for preview. Open it with the system app.", es: "El archivo es demasiado grande para la vista previa. Ábrelo con la aplicación del sistema." },
  "找不到工作表": { en: "Worksheet not found", es: "No se encontró la hoja de cálculo" },
  "工作表": { en: "Worksheet", es: "Hoja de cálculo" },
  "无法将此文件读取为文本": { en: "This file could not be read as text", es: "No se pudo leer este archivo como texto" },
  "无法显示此 PDF 页面": { en: "This PDF page could not be displayed", es: "No se pudo mostrar esta página del PDF" },
  "当前系统无法播放或显示此文件": { en: "This system cannot play or display this file", es: "Este sistema no puede reproducir ni mostrar este archivo" },
  "缩小": { en: "Zoom out", es: "Alejar" },
  "放大": { en: "Zoom in", es: "Acercar" },
  "用内置编辑器打开": { en: "Open in built-in editor", es: "Abrir en el editor integrado" },
  "选择 {0}": { en: "Select {0}", es: "Seleccionar {0}" },
  "已选 {0} 项": { en: "{0} selected", es: "{0} seleccionados" },
  "另存为": { en: "Save as", es: "Guardar como" },
  "所选文件类型不匹配": { en: "The selected file type does not match", es: "El tipo de archivo seleccionado no coincide" },
  "已存在同名文件，是否覆盖 {0}？": { en: "A file already exists. Replace {0}?", es: "Ya existe un archivo. ¿Reemplazar {0}?" },
  "请输入绝对路径": { en: "Enter an absolute path", es: "Escribe una ruta absoluta" },
  "文件操作失败：{0}": { en: "File operation failed: {0}", es: "Error en la operación de archivos: {0}" },
  "正在读取文件夹…": { en: "Reading folder…", es: "Leyendo carpeta…" },
  "无法读取文件夹：{0}": { en: "Could not read folder: {0}", es: "No se pudo leer la carpeta: {0}" },
  "没有符合筛选条件的文件": { en: "No files match the filter", es: "Ningún archivo coincide con el filtro" },
  "此文件夹为空": { en: "This folder is empty", es: "Esta carpeta está vacía" },
  "大小": { en: "Size", es: "Tamaño" },
  "修改时间": { en: "Modified", es: "Modificación" },
  "操作": { en: "Actions", es: "Acciones" },
  "文件": { en: "File", es: "Archivo" },
  "打开{0} {1}": { en: "Open {0} {1}", es: "Abrir {0} {1}" },
  "在新标签中打开": { en: "Open in a new tab", es: "Abrir en otra pestaña" },
  "复制当前路径": { en: "Copy current path", es: "Copiar ruta actual" },
  "复制路径": { en: "Copy path", es: "Copiar ruta" },
  "已复制路径": { en: "Path copied", es: "Ruta copiada" },
  "网页导航": { en: "Web navigation", es: "Navegación web" },
  "后退": { en: "Back", es: "Atrás" },
  "前进": { en: "Forward", es: "Adelante" },
  "地址栏": { en: "Address bar", es: "Barra de direcciones" },
  "输入网址或搜索词": { en: "Enter a URL or search term", es: "Escribe una URL o búsqueda" },
  "在上方地址栏中输入网址或搜索词": { en: "Enter a URL or a search term in the address bar", es: "Escribe una URL o búsqueda en la barra de direcciones" },
  "浏览器操作失败：{0}": { en: "Browser operation failed: {0}", es: "Error en el navegador: {0}" },
  "无法在应用内打开此地址": { en: "This address cannot be opened here", es: "Esta dirección no se puede abrir aquí" },
  "正在加载网页…": { en: "Loading page…", es: "Cargando página…" },
  "书签": { en: "Bookmarks", es: "Marcadores" },
  "管理书签": { en: "Manage bookmarks", es: "Gestionar marcadores" },
  "书签显示位置": { en: "Bookmark placement", es: "Ubicación de los marcadores" },
  "左侧标签页栏": { en: "Left tab sidebar", es: "Barra lateral de pestañas" },
  "浏览器顶部": { en: "Top of browser", es: "Parte superior del navegador" },
  "保存书签": { en: "Save bookmark", es: "Guardar marcador" },
  "保存到": { en: "Save to", es: "Guardar en" },
  "书签根目录": { en: "Bookmarks root", es: "Raíz de marcadores" },
  "新建书签文件夹": { en: "New bookmark folder", es: "Nueva carpeta de marcadores" },
  "文件夹名称": { en: "Folder name", es: "Nombre de la carpeta" },
  "暂无书签": { en: "No bookmarks yet", es: "Todavía no hay marcadores" },
  "正在加载书签…": { en: "Loading bookmarks…", es: "Cargando marcadores…" },
  "书签已保存": { en: "Bookmark saved", es: "Marcador guardado" },
  "书签操作失败：{0}": { en: "Bookmark action failed: {0}", es: "Error en la operación con marcadores: {0}" },
  "请输入 1 到 100 个字符的文件夹名称": { en: "Enter a folder name with 1 to 100 characters", es: "Introduce un nombre de carpeta de entre 1 y 100 caracteres" },
  "书签文件夹不存在": { en: "Bookmark folder not found", es: "No se encontró la carpeta de marcadores" },
  "检查更新": { "en": "Check for updates", "es": "Buscar actualizaciones" },
  "下载更新": { en: "Download update", es: "Descargar actualización" },
  "重新下载": { en: "Download again", es: "Volver a descargar" },
  "下载进度": { en: "Download progress", es: "Progreso de la descarga" },
  "正在下载 v{0}…": { en: "Downloading v{0}…", es: "Descargando v{0}…" },
  "已下载并校验 v{0}": { en: "Downloaded and verified v{0}", es: "Se descargó y verificó la versión {0}" },
  "立即安装": { en: "Install now", es: "Instalar ahora" },
  "稍后安装": { en: "Install later", es: "Instalar más tarde" },
  "小助手将退出并安装更新，完成后自动重启。请先保存工作。": { en: "The app will close, install the update and restart automatically. Save your work first.", es: "La aplicación se cerrará, instalará la actualización y se reiniciará automáticamente. Guarda tu trabajo primero." },
  "小助手将退出并打开安装包。请先保存工作，按系统提示完成安装后重新打开小助手。": { en: "The app will close and open the installer. Save your work first, follow the system prompts, then reopen the app.", es: "La aplicación se cerrará y abrirá el instalador. Guarda tu trabajo, sigue las instrucciones del sistema y vuelve a abrir la aplicación." },
  "请打开发布页手动下载。": { en: "Open the release page to download manually.", es: "Abre la página de versiones para descargar manualmente." },
  "下载失败，请检查网络后重试。": { en: "Download failed. Check your connection and try again.", es: "Error de descarga. Comprueba la conexión y vuelve a intentarlo." },
  "更新包校验失败，请重新下载。": { en: "Update verification failed. Download it again.", es: "No se pudo verificar la actualización. Vuelve a descargarla." },
  "无法读写更新包，请检查磁盘空间和权限。": { en: "Cannot read or write the update. Check disk space and permissions.", es: "No se puede leer o escribir la actualización. Comprueba el espacio en disco y los permisos." },
  "更新信息已失效，请重新检查更新。": { en: "Update information expired. Check again.", es: "La información de la actualización caducó. Vuelve a buscar actualizaciones." },
  "暂时无法退出，请保存工作后重试。": { en: "Cannot quit right now. Save your work and try again.", es: "No se puede salir ahora. Guarda tu trabajo y vuelve a intentarlo." },
  "无法启动安装程序，请重试或打开发布页手动安装。": { en: "Could not start the installer. Try again or install manually from the release page.", es: "No se pudo iniciar el instalador. Vuelve a intentarlo o instala manualmente desde la página de versiones." },
  "已成功更新至 v{0}": { en: "Successfully updated to v{0}", es: "Se actualizó a la versión {0} correctamente" },
  "更新未完成，请重新检查更新。": { en: "Update did not finish. Check for updates again.", es: "La actualización no se completó. Vuelve a buscar actualizaciones." },
  "正在检查更新…": { "en": "Checking for updates…", "es": "Buscando actualizaciones…" },
  "发现新版本 v{0}": { "en": "Version v{0} is available", "es": "La versión v{0} está disponible" },
  "当前版本无需更新。": { "en": "No update is needed for this version.", "es": "Esta versión no requiere actualización." },
  "GitHub 暂时限制了更新查询，请稍后重试。": { "en": "GitHub has temporarily limited update checks. Try again later.", "es": "GitHub ha limitado temporalmente las consultas. Inténtalo de nuevo más tarde." },
  "未找到可用的 GitHub 正式版本。": { "en": "No stable GitHub release was found.", "es": "No se encontró una versión estable en GitHub." },
  "暂时无法连接 GitHub，请稍后重试。": { "en": "GitHub is temporarily unreachable. Try again later.", "es": "No se puede conectar con GitHub. Inténtalo de nuevo más tarde." },
  "打开发布页": { "en": "Open releases", "es": "Abrir publicaciones" },
  "事项日期显示": { "en": "Item date display", "es": "Fecha en los asuntos" },
  "在事项内容前显示创建日期，可用于主列表和紧凑列表。": { "en": "Show when an item was created before its text in both the main and compact lists.", "es": "Muestra la fecha de creación antes del texto de cada asunto en la lista principal y en la compacta." },
  "不显示": { "en": "Hidden", "es": "Oculta" },
  "星期": { "en": "Weekday", "es": "Día de la semana" },
  "简短日期": { "en": "Short date", "es": "Fecha corta" },
  "创建于 {0}": { "en": "Created {0}", "es": "Creada el {0}" },
  "保存事项日期显示失败：{0}": { "en": "Could not save item date display: {0}", "es": "No se pudo guardar cómo se muestra la fecha: {0}" },
  "时间轴": { "en": "Timeline", "es": "Cronología" },
  "事项时间轴": { "en": "Item timeline", "es": "Cronología de asuntos" },
  "按日": { "en": "By day", "es": "Por día" },
  "按周": { "en": "By week", "es": "Por semana" },
  "按月": { "en": "By month", "es": "Por mes" },
  "日期未知": { "en": "Unknown date", "es": "Fecha desconocida" },
  "保存事项时间轴失败：{0}": { "en": "Could not save item timeline: {0}", "es": "No se pudo guardar la cronología de asuntos: {0}" },
  "编辑事项": { "en": "Edit item", "es": "Editar asunto" },
  "编辑事项“{0}”": { "en": "Edit item ‘{0}’", "es": "Editar el asunto «{0}»" },
  "事项已更新": { "en": "Item updated", "es": "Asunto actualizado" },
  "事项内容需要在 1～200 个字符之间": { "en": "Enter between 1 and 200 characters for the item.", "es": "Escribe entre 1 y 200 caracteres para el asunto." },
  "此事项已不存在": { "en": "This item no longer exists.", "es": "Este asunto ya no existe." },
  "系统 Shell": {"en":"System shell","es":"Shell del sistema"},
  "应用界面与运行版本不一致，请完全退出并重新启动小助手。": {"en":"The interface and running app versions do not match. Fully quit and restart Assistant.","es":"La interfaz y la aplicación en ejecución tienen versiones distintas. Cierra por completo el asistente y vuelve a iniciarlo."},
  "终端正在加载，请稍候": {"en":"Terminal is loading. Please wait.","es":"El terminal se está cargando. Espera un momento."},
  "终端": {"en":"Terminal","es":"Terminal"},
  "本地终端与 SSH": {"en":"Local terminals and SSH","es":"Terminales locales y SSH"},
  "终端设置": {"en":"Terminal settings","es":"Ajustes del terminal"},
  "会话": {"en":"Sessions","es":"Sesiones"},
  "连接中…": {"en":"Connecting…","es":"Conectando…"},
  "已连接": {"en":"Connected","es":"Conectado"},
  "连接失败": {"en":"Connection failed","es":"Error de conexión"},
  "已结束": {"en":"Ended","es":"Finalizado"},
  "新建会话": {"en":"New session","es":"Nueva sesión"},
  "已存连接": { en: "Profiles", es: "Perfiles" },
  "打开已存连接": { en: "Open a profile", es: "Abrir un perfil" },
  "搜索会话": { en: "Search sessions", es: "Buscar sesiones" },
  "搜索已存连接": { en: "Search profiles", es: "Buscar perfiles" },
  "用当前连接新建会话": { en: "New session with current profile", es: "Nueva sesión con el perfil actual" },
  "没有匹配的会话或连接": { en: "No matching sessions or connections", es: "No hay sesiones ni conexiones coincidentes" },
  "编辑连接": {"en":"Edit connection","es":"Editar conexión"},
  "清除保存的凭据": {"en":"Forget saved credentials","es":"Borrar credenciales guardadas"},
  "删除连接": {"en":"Delete connection","es":"Eliminar conexión"},
  "新建终端": {"en":"New terminal","es":"Nuevo terminal"},
  "本地终端": {"en":"Local terminal","es":"Terminal local"},
  "SSH 连接": {"en":"SSH connection","es":"Conexión SSH"},
  "搜索会话或连接": {"en":"Search sessions or connections","es":"Buscar sesiones o conexiones"},
  "本地": {"en":"Local","es":"Local"},
  "远程": {"en":"Remote","es":"Remoto"},
  "点击加号创建第一个终端": {"en":"Use + to create your first terminal","es":"Usa + para crear tu primer terminal"},
  "开发环境": {"en":"Development","es":"Desarrollo"},
  "测试环境": {"en":"Test","es":"Pruebas"},
  "生产环境": {"en":"Production","es":"Producción"},
  "本地与远程工作空间": {"en":"Local and remote workspaces","es":"Espacios de trabajo locales y remotos"},
  "从这里连接你的工作环境": {"en":"Connect to your workspace","es":"Conecta con tu entorno de trabajo"},
  "创建本地终端，或通过 SSH 连接服务器。": {"en":"Create a local terminal or connect to a server over SSH.","es":"Crea un terminal local o conecta a un servidor por SSH."},
  "加载中…": {"en":"Loading…","es":"Cargando…"},
  "远程文件": {"en":"Remote files","es":"Archivos remotos"},
  "认证凭据保存在本机，不进入 AI 对话": {"en":"Credentials stay on this computer, outside AI chats","es":"Las credenciales permanecen en este equipo, fuera del chat con IA"},
  "个连接": {"en":"connections","es":"conexiones"},
  "会话已结束": {"en":"Session ended","es":"Sesión finalizada"},
  "正在核对服务器指纹…": {"en":"Checking the server fingerprint…","es":"Comprobando la huella del servidor…"},
  "服务器指纹发生变化，请先通过可信渠道核对。": {"en":"The server fingerprint changed. Verify it through a trusted channel first.","es":"La huella del servidor cambió. Verifícala primero por un canal de confianza."},
  "首次连接，请通过可信渠道核对服务器指纹。": {"en":"First connection: verify the fingerprint through a trusted channel.","es":"Primera conexión: verifica la huella por un canal de confianza."},
  "原指纹": {"en":"Previous fingerprint","es":"Huella anterior"},
  "服务器身份已变化": {"en":"Server identity changed","es":"La identidad del servidor cambió"},
  "确认服务器身份": {"en":"Verify server identity","es":"Verificar identidad del servidor"},
  "信任并继续": {"en":"Trust and continue","es":"Confiar y continuar"},
  "连接服务器": {"en":"Connect to server","es":"Conectar al servidor"},
  "私钥口令": {"en":"Key passphrase","es":"Frase de la clave privada"},
  "登录密码": {"en":"Login password","es":"Contraseña de acceso"},
  "留空使用已保存的凭据": {"en":"Leave blank to use saved credentials","es":"Deja vacío para usar las credenciales guardadas"},
  "保存到系统凭据库": {"en":"Save in the system credential store","es":"Guardar en el almacén de credenciales del sistema"},
  "仅用于本机 SSH 认证，不发送给 AI。": {"en":"Used only for local SSH authentication; never sent to AI.","es":"Solo se usa para autenticar SSH en este equipo; no se envía a la IA."},
  "连接": {"en":"Connect","es":"Conectar"},
  "请先关闭当前弹窗": {"en":"Close the current dialog first","es":"Cierra primero el diálogo actual"},
  "例如：开发服务器": {"en":"For example: Development server","es":"Por ejemplo: Servidor de desarrollo"},
  "名称（选填）": {"en":"Name (optional)","es":"Nombre (opcional)"},
  "留空使用 {0}": {"en":"Leave blank to use {0}","es":"Deja en blanco para usar {0}"},
  "例如：项目调试": {"en":"For example: Project debugging","es":"Por ejemplo: Depuración del proyecto"},
  "起始目录": {"en":"Starting directory","es":"Directorio inicial"},
  "留空使用用户目录": {"en":"Leave blank for your home directory","es":"Deja vacío para usar tu carpeta personal"},
  "服务器地址": {"en":"Server address","es":"Dirección del servidor"},
  "端口": {"en":"Port","es":"Puerto"},
  "用户名": {"en":"Username","es":"Usuario"},
  "认证方式": {"en":"Authentication","es":"Autenticación"},
  "密码": {"en":"Password","es":"Contraseña"},
  "私钥": {"en":"Private key","es":"Clave privada"},
  "私钥文件": {"en":"Private key file","es":"Archivo de clave privada"},
  "默认远程目录": {"en":"Default remote directory","es":"Directorio remoto predeterminado"},
  "留空使用服务器默认目录": {"en":"Leave blank for the server default","es":"Deja vacío para usar el directorio del servidor"},
  "远程目录与 AI 命令首版按 Linux / POSIX Shell 处理。": {"en":"Remote paths and AI commands currently use Linux / POSIX shell conventions.","es":"Las rutas remotas y los comandos de IA usan convenciones de Linux / POSIX."},
  "分组": {"en":"Group","es":"Grupo"},
  "环境": {"en":"Environment","es":"Entorno"},
  "未标记": {"en":"Unmarked","es":"Sin marcar"},
  "关闭此 SSH 会话？远端任务可能仍在运行。": {"en":"Close this SSH session? Remote jobs may keep running.","es":"¿Cerrar esta sesión SSH? Las tareas remotas pueden seguir ejecutándose."},
  "关闭此终端及其中运行的本地程序？": {"en":"Close this terminal and its local programs?","es":"¿Cerrar este terminal y sus programas locales?"},
  "关闭会话": {"en":"Close session","es":"Cerrar sesión"},
  "删除连接配置及保存的凭据？已打开的会话可继续使用。": {"en":"Delete this connection and its saved credentials? Open sessions can continue.","es":"¿Eliminar la conexión y sus credenciales guardadas? Las sesiones abiertas pueden continuar."},
  "清除这条连接保存的密码或私钥口令？": {"en":"Forget this connection's saved password or key passphrase?","es":"¿Borrar la contraseña o frase de clave guardada para esta conexión?"},
  "已清除保存的凭据": {"en":"Saved credentials removed","es":"Credenciales guardadas eliminadas"},
  "远程已有同名文件，确认覆盖？": {"en":"A remote file with this name exists. Replace it?","es":"Ya existe un archivo remoto con ese nombre. ¿Reemplazarlo?"},
  "新建文件夹": {"en":"New folder","es":"Nueva carpeta"},
  "删除远程文件或空文件夹？": {"en":"Delete this remote file or empty folder?","es":"¿Eliminar este archivo remoto o carpeta vacía?"},
  "请先在终端中选中文字": {"en":"Select text in the terminal first","es":"Selecciona primero texto en el terminal"},
  "解释下面选中的终端输出：": {"en":"Explain the selected terminal output:","es":"Explica la salida seleccionada del terminal:"},
  "远程路径": {"en":"Remote path","es":"Ruta remota"},
  "打开目录": {"en":"Open directory","es":"Abrir directorio"},
  "项": {"en":"items","es":"elementos"},
  "文件夹": {"en":"Folder","es":"Carpeta"},
  "符号链接": {"en":"Symbolic link","es":"Enlace simbólico"},
  "下载": {"en":"Download","es":"Descargar"},
  "此目录没有可显示的文件": {"en":"No files to display in this directory","es":"No hay archivos que mostrar en este directorio"},
  "目录较大，仅显示前 2000 项": {"en":"Large directory: showing the first 2,000 items","es":"Directorio grande: se muestran los primeros 2000 elementos"},
  "传输完成": {"en":"Transfer complete","es":"Transferencia completada"},
  "执行 AI": {"en":"AI agent","es":"Agente de IA"},
  "跟随主 AI": {"en":"Use primary AI","es":"Usar IA principal"},
  "逐项确认后执行 · 独立通道 · 不读取键盘输入": {"en":"Approve each action · Separate channel · No keyboard input shared","es":"Confirma cada acción · Canal separado · Sin compartir pulsaciones"},
  "任意命令以目标账号权限运行，不属于系统沙箱。": {"en":"Commands use the target account's privileges, without a system sandbox.","es":"Los comandos usan los permisos de la cuenta de destino, sin aislamiento del sistema."},
  "让 AI 协助当前会话": {"en":"Ask AI to help with this session","es":"Pide ayuda a la IA con esta sesión"},
  "描述任务，AI 会先请求确认具体操作。终端历史不会自动发送。": {"en":"Describe a task. AI asks you to approve actions; terminal history is not sent automatically.","es":"Describe una tarea. La IA pide confirmar las acciones; el historial no se envía automáticamente."},
  "确认执行": {"en":"Approve execution","es":"Confirmar ejecución"},
  "描述任务，Ctrl+Enter 发送": {"en":"Describe a task; Ctrl+Enter to send","es":"Describe una tarea; Ctrl+Enter para enviar"},
  "操作结果会经过限量与脱敏": {"en":"Results are limited and sensitive values filtered","es":"Los resultados se limitan y los datos sensibles se filtran"},
  "终端外观": {"en":"Terminal appearance","es":"Aspecto del terminal"},
  "应用于当前及新建会话": {"en":"Applies to current and new sessions","es":"Se aplica a sesiones actuales y nuevas"},
  "终端主题": {"en":"Terminal theme","es":"Tema del terminal"},
  "深色": {"en":"Dark","es":"Oscuro"},
  "浅色": {"en":"Light","es":"Claro"},
  "终端字号": {"en":"Terminal font size","es":"Tamaño de letra del terminal"},
  "历史回滚行数": {"en":"Scrollback lines","es":"Líneas de historial"},
  "限制每个会话保留的输出，控制内存占用": {"en":"Limit retained output per session to control memory use","es":"Limita la salida conservada por sesión para controlar la memoria"},
  "SSH 密码与私钥口令保存在本机系统凭据库，可在连接菜单中清除。": {"en":"SSH passwords and key passphrases are saved in the local system credential store. Remove them from the connection menu.","es":"Las contraseñas SSH y frases de clave se guardan en el almacén local del sistema. Puedes borrarlas desde el menú de conexión."},
  "AI 每次读取文件或执行命令均需确认。任意命令拥有目标账号的权限；本机命令没有系统沙箱，远端停止也需要核对实际任务状态。": {"en":"Every AI file read or command needs approval. Commands use the target account's privileges. Local commands are not sandboxed; verify remote jobs after requesting a stop.","es":"Cada lectura o comando de IA requiere confirmación. Usa los permisos de la cuenta de destino. Los comandos locales no están aislados; verifica las tareas remotas tras solicitar su detención."},
  "展开或收起会话列表": {"en":"Toggle session list","es":"Mostrar u ocultar sesiones"},
  "重新连接": {"en":"Reconnect","es":"Reconectar"},
  "清空终端显示": {"en":"Clear terminal display","es":"Limpiar pantalla del terminal"},
  "关闭面板": {"en":"Close panel","es":"Cerrar panel"},
  "选择私钥文件": {"en":"Choose private key file","es":"Elegir archivo de clave privada"},
  "上传文件": {"en":"Upload files","es":"Subir archivos"},
  "上一级": {"en":"Parent directory","es":"Directorio superior"},
  "取消传输": {"en":"Cancel transfer","es":"Cancelar transferencia"},
  "解释选中内容": {"en":"Explain selected text","es":"Explicar texto seleccionado"},
  "未保存的会话": {"en":"Unsaved sessions","es":"Sesiones sin guardar"},
  "执行终端命令": {"en":"Execute terminal command","es":"Ejecutar comando del terminal"},
  "查看远程目录": {"en":"List remote directory","es":"Listar directorio remoto"},
  "读取远程文件": {"en":"Read remote file","es":"Leer archivo remoto"},
  "截图模式": {"en":"Capture mode","es":"Modo de captura"},
  "完整标注": {"en":"Full annotation","es":"Anotación completa"},
  "原生快速（试用）": {"en":"Native quick capture (trial)","es":"Captura nativa rápida (prueba)"},
  "框选后复制 · Enter 确认 · Esc 取消": {"en":"Select and copy · Enter to confirm · Esc to cancel","es":"Seleccionar y copiar · Enter para confirmar · Esc para cancelar"},
  "本次运行的截图按钮与快捷键使用此模式；原生原型支持框选、复制和取消。": {"en":"The screenshot button and shortcut use this mode for this run. The native prototype supports selection, copying and cancellation.","es":"El botón y el atajo usan este modo durante esta sesión. El prototipo nativo permite seleccionar, copiar y cancelar."},
  "拖动框选 · Enter / 双击复制 · Esc / 右键取消": {"en":"Drag to select · Enter / double-click to copy · Esc / right-click to cancel","es":"Arrastra para seleccionar · Enter / doble clic para copiar · Esc / clic derecho para cancelar"},
  "捕获时暂时隐藏小助手": {"en":"Temporarily hide the assistant during capture","es":"Ocultar temporalmente el asistente durante la captura"},
  "复制并完成 Enter": {"en":"Copy and finish Enter","es":"Copiar y finalizar Enter"},
  "图片已复制": {"en":"Image copied","es":"Imagen copiada"},
  "编辑提醒": {"en":"Edit reminder","es":"Editar recordatorio"},
  "提醒已更新": {"en":"Reminder updated","es":"Recordatorio actualizado"},
  "请先配置 API 密钥": {"en": "Configure an API key first", "es": "Configura primero una clave API"},
  "配置并选中模型后即可使用 AI 功能。": {"en": "Configure and select a model to use AI.", "es": "Configura y selecciona un modelo para usar la IA."},
  "前往配置密钥": {"en": "Configure API key", "es": "Configurar clave API"},
  "按住拖动排序，或按 Alt 加上下方向键": {"en": "Drag to reorder, or use Alt + Up/Down", "es": "Arrastra para ordenar o usa Alt + Arriba/Abajo"},
  "调整顺序": {"en": "Reorder", "es": "Cambiar orden"},
  "勾选显示，按住左侧手柄拖动排序；自动保存。": {"en": "Check to show. Drag the left handles to reorder. Changes save automatically.", "es": "Marca para mostrar. Arrastra las asas para ordenar. Se guarda automáticamente."},
  "保存排序失败：{0}": {"en": "Could not save order: {0}", "es": "No se pudo guardar el orden: {0}"},

  "所有提醒": {"en": "All reminders", "es": "Todos los recordatorios"},
  "新增提醒": {"en": "New reminder", "es": "Nuevo recordatorio"},
  "提醒方式": {"en": "Reminder type", "es": "Tipo de recordatorio"},
  "倒计时": {"en": "Countdown", "es": "Cuenta atrás"},
  "指定时间": {"en": "Date and time", "es": "Fecha y hora"},
  "到点后在屏幕顶部约 100px 处显示横条提醒；关闭后仅在列表中标记到点。": {"en": "Show a banner about 100px below the top of the screen when due. Otherwise, mark it in the list only.", "es": "Muestra una franja a unos 100 px del borde superior. Si se desactiva, solo se marca en la lista."},

  "定时器": {"en": "Timer", "es": "Temporizador"},
  "提醒": {"en": "Reminder", "es": "Recordatorio"},
  "提醒内容": {"en": "Message", "es": "Mensaje"},
  "例如：起身活动一下": {"en": "For example: take a stretch break", "es": "Por ejemplo: levántate y estírate"},
  "小时": {"en": "Hours", "es": "Horas"},
  "分钟": {"en": "Minutes", "es": "Minutos"},
  "秒": {"en": "Seconds", "es": "Segundos"},
  "提醒时间": {"en": "Reminder time", "es": "Hora del recordatorio"},
  "屏幕弹窗提醒": {"en": "On-screen alert", "es": "Aviso en pantalla"},
  "开始倒计时": {"en": "Start timer", "es": "Iniciar temporizador"},
  "添加提醒": {"en": "Add reminder", "es": "Añadir recordatorio"},
  "已到时间": {"en": "Time is up", "es": "Se acabó el tiempo"},
  "已处理": {"en": "Dismissed", "es": "Atendido"},
  "屏幕提醒已开启": {"en": "On-screen alert enabled", "es": "Aviso en pantalla activado"},
  "仅列表提醒": {"en": "List reminder only", "es": "Solo recordatorio en la lista"},
  "知道了": {"en": "Got it", "es": "Entendido"},
  "5 分钟后再提醒": {"en": "Remind me in 5 minutes", "es": "Recordar en 5 minutos"},
  "还没有定时器": {"en": "No timers yet", "es": "Aún no hay temporizadores"},
  "还没有提醒": {"en": "No reminders yet", "es": "Aún no hay recordatorios"},
  "倒计时结束": {"en": "Timer finished", "es": "Temporizador finalizado"},
  "提醒时间到了": {"en": "Reminder due", "es": "Es hora del recordatorio"},
  "定时器到时间了": {"en": "Your timer has finished", "es": "El temporizador ha finalizado"},
  "项待处理": {"en": "pending", "es": "pendientes"},
  "按 Esc 关闭当前提醒": {"en": "Press Esc to dismiss this alert", "es": "Pulsa Esc para cerrar este aviso"},
  "操作失败，请重试": {"en": "Action failed. Please try again", "es": "Error. Inténtalo de nuevo"},
  "倒计时已开始": {"en": "Timer started", "es": "Temporizador iniciado"},
  "提醒已添加": {"en": "Reminder added", "es": "Recordatorio añadido"},
  "设置倒计时，专注工作或稍作休息。": {"en": "Set a timer to focus or take a break.", "es": "Programa un temporizador para concentrarte o descansar."},
  "选择日期时间，到点提醒重要事项。": {"en": "Choose when to be reminded.", "es": "Elige cuándo recibir el recordatorio."},
  "开启后在屏幕正中间滑入提醒；关闭后仅在列表中标记到点。退出期间的提醒将在下次启动时补显示。": {"en": "When enabled, an alert slides into the center of the screen. Otherwise, due tasks are marked in the list. Missed alerts appear on the next launch.", "es": "Si se activa, el aviso se desliza al centro de la pantalla. Si no, se marca en la lista. Los avisos pendientes aparecen al volver a abrir la aplicación."},

  "保存模型「{0}」失败：{1}": { "en": "Could not save model “{0}”: {1}", "es": "No se pudo guardar el modelo «{0}»: {1}" },
  "未命名模型": { "en": "Unnamed model", "es": "Modelo sin nombre" },
  "配置名称：请输入 1～80 个字符": { "en": "Configuration name: enter 1–80 characters", "es": "Nombre de configuración: introduce entre 1 y 80 caracteres" },
  "模型 ID：请输入 1～200 个字符": { "en": "Model ID: enter 1–200 characters", "es": "ID del modelo: introduce entre 1 y 200 caracteres" },
  "默认翻译语言：请输入 1～30 个字符": { "en": "Default translation language: enter 1–30 characters", "es": "Idioma de traducción: introduce entre 1 y 30 caracteres" },
  "服务地址：请输入有效的模型服务地址": { "en": "Service URL: enter a valid model service URL", "es": "URL del servicio: introduce una URL válida" },
  "服务地址：云端服务需使用 HTTPS；本机服务可使用 HTTP": { "en": "Service URL: cloud services require HTTPS; local services may use HTTP", "es": "URL del servicio: los servicios en la nube requieren HTTPS; los locales pueden usar HTTP" },
  "服务地址：服务地址不能包含账号、查询参数或片段": { "en": "Service URL: remove credentials, query parameters and fragments", "es": "URL del servicio: elimina credenciales, parámetros y fragmentos" },
  "本机数据库：无法打开模型配置存储，请检查目录权限": { "en": "Local database: cannot open model storage. Check folder permissions.", "es": "Base de datos local: no se puede abrir el almacenamiento. Revisa los permisos de la carpeta." },
  "模型配置：无法编码保存数据": { "en": "Model configuration: could not encode data for saving", "es": "Configuración del modelo: no se pudieron codificar los datos para guardar" },
  "本机数据库：模型配置写入失败，请检查磁盘空间和目录权限": { "en": "Local database: could not save model configuration. Check disk space and folder permissions.", "es": "Base de datos local: no se pudo guardar el modelo. Revisa el espacio en disco y los permisos." },
  "已固定位置并置顶": {
    "en": "Position locked and window pinned",
    "es": "Posición bloqueada y ventana fijada"
  },
  "已解除固定": {
    "en": "Window unpinned",
    "es": "Ventana liberada"
  },
  "小助手": {
    "en": "Assistant",
    "es": "Asistente"
  },
  "最小化": {
    "en": "Minimize",
    "es": "Minimizar"
  },
  "收起到系统托盘": {
    "en": "Hide to system tray",
    "es": "Ocultar en el área de notificación"
  },
  "解除固定与置顶": {
    "en": "Unlock and unpin",
    "es": "Desbloquear y liberar"
  },
  "固定位置并置顶": {
    "en": "Lock position and keep on top",
    "es": "Bloquear posición y mantener encima"
  },
  "写下要做的事…": {
    "en": "Write a task…",
    "es": "Escribe una tarea…"
  },
  "事项内容": {
    "en": "Item text",
    "es": "Texto del asunto"
  },
  "添加中…": {
    "en": "Adding…",
    "es": "Añadiendo…"
  },
  "添加": {
    "en": "Add",
    "es": "Añadir"
  },
  "项待完成": {
    "en": "pending",
    "es": "pendientes"
  },
  "紧凑列表 ↗": {
    "en": "Compact list ↗",
    "es": "Lista compacta ↗"
  },
  "删除": {
    "en": "Delete",
    "es": "Eliminar"
  },
  "删除事项": {
    "en": "Delete item",
    "es": "Eliminar asunto"
  },
  "标记未完成": {
    "en": "Mark incomplete",
    "es": "Marcar como pendiente"
  },
  "标记完成": {
    "en": "Mark complete",
    "es": "Marcar como completada"
  },
  "还没有事项": {
    "en": "No items yet",
    "es": "Aún no hay asuntos"
  },
  "在上方输入框写下第一件事": {
    "en": "Write your first task above",
    "es": "Escribe tu primera tarea arriba"
  },
  "随手记下想法、线索或临时信息…": {
    "en": "Jot down an idea or a quick note…",
    "es": "Anota una idea o una nota rápida…"
  },
  "笔记内容": {
    "en": "Note text",
    "es": "Texto de la nota"
  },
  "条笔记": {
    "en": "notes",
    "es": "notas"
  },
  "取消编辑": {
    "en": "Cancel editing",
    "es": "Cancelar edición"
  },
  "保存中…": {
    "en": "Saving…",
    "es": "Guardando…"
  },
  "保存修改": {
    "en": "Save changes",
    "es": "Guardar cambios"
  },
  "保存笔记": {
    "en": "Save note",
    "es": "Guardar nota"
  },
  "编辑": {
    "en": "Edit",
    "es": "Editar"
  },
  "还没有笔记": {
    "en": "No notes yet",
    "es": "Aún no hay notas"
  },
  "在上方输入，随时保存一条": {
    "en": "Write above and save anytime",
    "es": "Escribe arriba y guarda cuando quieras"
  },
  "事项与笔记切换": {
    "en": "Switch between items and notes",
    "es": "Cambiar entre asuntos y notas"
  },
  "事项": {
    "en": "Items",
    "es": "Asuntos"
  },
  "笔记": {
    "en": "Notes",
    "es": "Notas"
  },
  "电脑列表": {
    "en": "Computers",
    "es": "Equipos"
  },
  "添加电脑": {
    "en": "Add computer",
    "es": "Añadir equipo"
  },
  "本机": {
    "en": "This computer",
    "es": "Este equipo"
  },
  "待绑定": {
    "en": "Not linked",
    "es": "Sin vincular"
  },
  "取消": {
    "en": "Cancel",
    "es": "Cancelar"
  },
  "电脑名称": {
    "en": "Computer name",
    "es": "Nombre del equipo"
  },
  "例如：家用电脑": {
    "en": "e.g. Home computer",
    "es": "Ej.: Equipo de casa"
  },
  "电脑改名": {
    "en": "Rename computer",
    "es": "Renombrar equipo"
  },
  "添加电脑档案": {
    "en": "Add computer profile",
    "es": "Añadir perfil de equipo"
  },
  "电脑系统": {
    "en": "Operating system",
    "es": "Sistema operativo"
  },
  "保存名称": {
    "en": "Save name",
    "es": "Guardar nombre"
  },
  "重命名": {
    "en": "Rename",
    "es": "Renombrar"
  },
  "改名": {
    "en": "Rename",
    "es": "Renombrar"
  },
  "工作台子栏目": {
    "en": "Workspace sections",
    "es": "Secciones del espacio de trabajo"
  },
  "当前电脑": {
    "en": "Current computer",
    "es": "Equipo actual"
  },
  "待绑定到另一台电脑": {
    "en": "Waiting to link to another computer",
    "es": "Pendiente de vincular a otro equipo"
  },
  "删除电脑档案": {
    "en": "Delete computer profile",
    "es": "Eliminar perfil de equipo"
  },
  "项目": {
    "en": "Projects",
    "es": "Proyectos"
  },
  "应用": {
    "en": "Apps",
    "es": "Aplicaciones"
  },
  "这台电脑尚未绑定": {
    "en": "This computer is not linked yet",
    "es": "Este equipo aún no está vinculado"
  },
  "项目与应用的路径属于各自的电脑。以后开启同步后，可在“": {
    "en": "Paths belong to each computer. When sync is available, link this profile on “",
    "es": "Las rutas pertenecen a cada equipo. Cuando haya sincronización, vincula este perfil en «"
  },
  "”上绑定此档案并添加入口。": {
    "en": "” and add shortcuts.",
    "es": "» y añade accesos directos."
  },
  "还没有电脑档案": {
    "en": "No computer profiles yet",
    "es": "Aún no hay perfiles de equipo"
  },
  "搜索": {
    "en": "Search ",
    "es": "Buscar "
  },
  "打开 ↗": {
    "en": "Open ↗",
    "es": "Abrir ↗"
  },
  "更多操作": {
    "en": "More actions",
    "es": "Más acciones"
  },
  "的更多操作": {
    "en": " — more actions",
    "es": " — más acciones"
  },
  "没有找到匹配项": {
    "en": "No matches found",
    "es": "No se encontraron resultados"
  },
  "还没有{0}": {
    "en": "No {0} yet",
    "es": "Aún no hay {0}"
  },
  "试试上方的添加按钮": {
    "en": "Try the Add button above",
    "es": "Prueba el botón Añadir de arriba"
  },
  "点击上方“添加{0}”": {
    "en": "Click Add {0} above",
    "es": "Haz clic en Añadir {0} arriba"
  },
  "名称": {
    "en": "Name",
    "es": "Nombre"
  },
  "输入显示名称": {
    "en": "Enter a display name",
    "es": "Introduce un nombre"
  },
  "浏览": {
    "en": "Browse",
    "es": "Examinar"
  },
  "保存": {
    "en": "Save",
    "es": "Guardar"
  },
  "项目文件夹": {
    "en": "Project folder",
    "es": "Carpeta del proyecto"
  },
  "应用入口": {
    "en": "App shortcut",
    "es": "Acceso a la aplicación"
  },
  "选择项目文件夹": {
    "en": "Select a project folder",
    "es": "Selecciona la carpeta del proyecto"
  },
  "选择程序文件或应用": {
    "en": "Select a program or app",
    "es": "Selecciona un programa o aplicación"
  },
  "编辑器": {
    "en": "Editor",
    "es": "Editor"
  },
  "选择编辑器程序": {
    "en": "Select an editor program",
    "es": "Selecciona un editor"
  },
  "移除入口": {
    "en": "Remove shortcut",
    "es": "Quitar acceso"
  },
  "功能显示": {
    "en": "Visible features",
    "es": "Funciones visibles"
  },
  "勾选需要显示的功能，自动保存；隐藏不删除数据。": {
    "en": "Choose which features to show. Saved automatically; hiding keeps your data.",
    "es": "Elige las funciones visibles. Se guarda automáticamente; ocultar no elimina datos."
  },
  "设置始终显示，可随时恢复隐藏的功能。": {
    "en": "Settings is always visible, so you can restore hidden features anytime.",
    "es": "Ajustes siempre está visible para restaurar funciones ocultas."
  },
  "开机启动": {
    "en": "Launch at login",
    "es": "Iniciar al entrar"
  },
  "登录系统后自动打开小助手": {
    "en": "Open Assistant when you sign in",
    "es": "Abrir el asistente al iniciar sesión"
  },
  "固定并置顶": {
    "en": "Always on top",
    "es": "Siempre encima"
  },
  "锁定位置，显示在普通窗口上方": {
    "en": "Lock position and stay above other windows",
    "es": "Bloquear posición y mantener sobre otras ventanas"
  },
  "数据保存在本机。点击右上角 × 收起到系统托盘，小助手继续运行。托盘菜单可显示或退出应用。": {
    "en": "Data stays on this computer. Click × to hide Assistant to the system tray while it keeps running. Use the tray menu to show or quit the app.",
    "es": "Los datos se guardan en este equipo. Pulsa × para ocultar el asistente en el área de notificación y mantenerlo en ejecución. Usa el menú del icono para mostrar o cerrar la aplicación."
  },
  "事项与笔记": {
    "en": "Items & Notes",
    "es": "Asuntos y notas"
  },
  "工作台": {
    "en": "Workspace",
    "es": "Espacio"
  },
  "工具": {
    "en": "Tools",
    "es": "Herramientas"
  },
  "设置": {
    "en": "Settings",
    "es": "Ajustes"
  },
  "正在录屏": {
    "en": "Recording",
    "es": "Grabando"
  },
  "展开": {
    "en": "Expand",
    "es": "Abrir"
  },
  "固定": {
    "en": "Pin",
    "es": "Fijar"
  },
  "新增事项": {
    "en": "New item",
    "es": "Nuevo asunto"
  },
  "新增": {
    "en": "New",
    "es": "Nueva"
  },
  "解除固定": {
    "en": "Unpin",
    "es": "Liberar"
  },
  "紧凑列表": {
    "en": "Compact list",
    "es": "Lista compacta"
  },
  "紧凑": {
    "en": "Compact",
    "es": "Compacta"
  },
  "展开主界面": {
    "en": "Open main window",
    "es": "Abrir ventana principal"
  },
  "＋ 新增": {
    "en": "＋ New",
    "es": "＋ Nueva"
  },
  "删除事项：": {
    "en": "Delete item: ",
    "es": "Eliminar asunto: "
  },
  "还没有事项，点击下方新增": {
    "en": "No items yet. Add one below.",
    "es": "Aún no hay asuntos. Añade una abajo."
  },
  "关闭": {
    "en": "Close",
    "es": "Cerrar"
  },
  "关闭新增事项": {
    "en": "Close new item",
    "es": "Cerrar nuevo asunto"
  },
  "{0}的操作": {
    "en": "Actions for {0}",
    "es": "Acciones de {0}"
  },
  "当前项目或应用尚未保存，确定离开吗？": {
    "en": "This project or app has unsaved changes. Leave anyway?",
    "es": "Este proyecto o aplicación tiene cambios sin guardar. ¿Salir?"
  },
  "电脑档案尚未保存，确定离开吗？": {
    "en": "This computer profile has unsaved changes. Leave anyway?",
    "es": "Este perfil tiene cambios sin guardar. ¿Salir?"
  },
  "当前入口尚未保存，确定切换吗？": {
    "en": "This shortcut has unsaved changes. Switch anyway?",
    "es": "Este acceso tiene cambios sin guardar. ¿Cambiar?"
  },
  "电脑档案尚未保存，确定切换吗？": {
    "en": "This computer profile has unsaved changes. Switch anyway?",
    "es": "Este perfil tiene cambios sin guardar. ¿Cambiar?"
  },
  "当前入口尚未保存，确定添加电脑吗？": {
    "en": "This shortcut has unsaved changes. Add a computer anyway?",
    "es": "Este acceso tiene cambios sin guardar. ¿Añadir un equipo?"
  },
  "删除电脑档案“{0}”及其项目、应用入口？": {
    "en": "Delete computer profile “{0}” and its project and app shortcuts?",
    "es": "¿Eliminar el perfil «{0}» y sus accesos a proyectos y aplicaciones?"
  },
  "电脑档案已删除": {
    "en": "Computer profile deleted",
    "es": "Perfil de equipo eliminado"
  },
  "当前输入的笔记尚未保存，确定改为编辑这条吗？": {
    "en": "Your current note is not saved. Edit this note instead?",
    "es": "Tu nota actual no está guardada. ¿Editar esta nota?"
  },
  "删除这条笔记？": {
    "en": "Delete this note?",
    "es": "¿Eliminar esta nota?"
  },
  "笔记已删除": {
    "en": "Note deleted",
    "es": "Nota eliminada"
  },
  "删除事项“{0}”？": {
    "en": "Delete item “{0}”?",
    "es": "¿Eliminar el asunto «{0}»?"
  },
  "事项已删除": {
    "en": "Item deleted",
    "es": "Asunto eliminado"
  },
  "选择程序或应用": {
    "en": "Select a program or application",
    "es": "Selecciona un programa o aplicación"
  },
  "从小助手移除“{0}”？磁盘文件不会删除。": {
    "en": "Remove “{0}” from Assistant? Files on disk will remain.",
    "es": "¿Quitar «{0}» del asistente? Los archivos del disco se conservarán."
  },
  "入口已移除": {
    "en": "Shortcut removed",
    "es": "Acceso eliminado"
  },
  "已发送打开请求": {
    "en": "Open request sent",
    "es": "Solicitud de apertura enviada"
  },
  "请输入事项内容": {
    "en": "Enter an item",
    "es": "Introduce un asunto"
  },
  "已加入事项列表": {
    "en": "Added to items",
    "es": "Añadido a asuntos"
  },
  "请输入笔记内容": {
    "en": "Enter a note",
    "es": "Introduce una nota"
  },
  "笔记已保存": {
    "en": "Note saved",
    "es": "Nota guardada"
  },
  "已保存": {
    "en": "Saved",
    "es": "Guardado"
  },
  "请输入电脑名称": {
    "en": "Enter a computer name",
    "es": "Introduce un nombre de equipo"
  },
  "电脑名称已更新": {
    "en": "Computer renamed",
    "es": "Equipo renombrado"
  },
  "电脑档案已添加": {
    "en": "Computer profile added",
    "es": "Perfil de equipo añadido"
  },
  "保存功能显示失败：{0}": {
    "en": "Could not save feature visibility: {0}",
    "es": "No se pudo guardar la visibilidad: {0}"
  },
  "已开启开机启动": {
    "en": "Launch at login enabled",
    "es": "Inicio automático activado"
  },
  "已关闭开机启动": {
    "en": "Launch at login disabled",
    "es": "Inicio automático desactivado"
  },
  "保存窗口位置失败": {
    "en": "Could not save window position",
    "es": "No se pudo guardar la posición"
  },
  "当前桌面环境不支持置顶": {
    "en": "This desktop environment does not support always on top",
    "es": "Este escritorio no permite mantener ventanas encima"
  },
  "初始化失败：{0}": {
    "en": "Initialization failed: {0}",
    "es": "Error al iniciar: {0}"
  },
  "恢复窗口失败：{0}": {
    "en": "Could not restore window: {0}",
    "es": "No se pudo restaurar la ventana: {0}"
  },
  "读取捕获设置失败：{0}": {
    "en": "Could not load capture settings: {0}",
    "es": "No se pudieron cargar los ajustes de captura: {0}"
  },
  "部分捕获快捷键未生效，请到设置中查看具体原因": {
    "en": "Some capture shortcuts are unavailable. See Settings for details.",
    "es": "Algunos atajos no están disponibles. Consulta los detalles en Ajustes."
  },
  "初始化快捷键失败：{0}": {
    "en": "Could not initialize shortcuts: {0}",
    "es": "No se pudieron inicializar los atajos: {0}"
  },
  "请先在设置中显示此功能": {
    "en": "Enable this feature in Settings first",
    "es": "Activa esta función en Ajustes"
  },
  "截图与录屏快捷键": {
    "en": "Capture shortcuts",
    "es": "Atajos de captura"
  },
  "应用运行时全局生效。录屏快捷键再次按下可停止录制。点击输入框并按组合键，再保存；Esc 撤销修改。": {
    "en": "Global while the app is running. Press the recording shortcut again to stop. Click a field, press a key combination, then save. Esc cancels edits.",
    "es": "Funcionan mientras la app está abierta. Pulsa de nuevo el atajo de grabación para detenerla. Haz clic en un campo, pulsa una combinación y guarda. Esc cancela."
  },
  "组合键需包含 Ctrl、Alt、Shift 或 Win/⌘。支持字母、数字、F1–F24、方向键等。Shift + 字母会占用对应的大写输入。": {
    "en": "Use Ctrl, Alt, Shift or Win/⌘. Letters, numbers, F1–F24 and arrows are supported. Shift + a letter overrides typing that uppercase letter.",
    "es": "Usa Ctrl, Alt, Shift o Win/⌘. Admite letras, números, F1–F24 y flechas. Shift + letra impide escribir esa mayúscula con Shift."
  },
  "快捷键": {
    "en": " shortcut",
    "es": ": atajo"
  },
  "未启用，点击后按组合键": {
    "en": "Disabled; click and press a shortcut",
    "es": "Desactivado; haz clic y pulsa un atajo"
  },
  "保存快捷键": {
    "en": "Save shortcut",
    "es": "Guardar atajo"
  },
  "停用快捷键": {
    "en": "Disable shortcut",
    "es": "Desactivar atajo"
  },
  "停用": {
    "en": "Disable ",
    "es": "Desactivar "
  },
  "常用工具": {
    "en": "Common tools",
    "es": "Herramientas"
  },
  "一键灭屏": { "en": "Turn off display", "es": "Apagar pantalla" },
  "绘画": { "en": "Drawing", "es": "Dibujo" },
  "绘画工具": { "en": "Drawing tools", "es": "Herramientas de dibujo" },
  "绘画画布": { "en": "Drawing canvas", "es": "Lienzo de dibujo" },
  "画笔": { "en": "Brush", "es": "Pincel" },
  "橡皮擦": { "en": "Eraser", "es": "Borrador" },
  "直线": { "en": "Line", "es": "Línea" },
  "矩形": { "en": "Rectangle", "es": "Rectángulo" },
  "椭圆": { "en": "Ellipse", "es": "Elipse" },
  "画笔颜色": { "en": "Brush color", "es": "Color del pincel" },
  "撤销": { "en": "Undo", "es": "Deshacer" },
  "重做": { "en": "Redo", "es": "Rehacer" },
  "清空画布": { "en": "Clear canvas", "es": "Limpiar lienzo" },
  "保存 PNG": { "en": "Save PNG", "es": "Guardar PNG" },
  "无法生成 PNG": { "en": "Could not generate the PNG", "es": "No se pudo generar el PNG" },
  "绘画已保存": { "en": "Drawing saved", "es": "Dibujo guardado" },
  "保存绘画失败：{0}": { "en": "Could not save the drawing: {0}", "es": "No se pudo guardar el dibujo: {0}" },
  "请打开桌面小助手": { "en": "Open Desktop Assistant", "es": "Abre el asistente de escritorio" },
  "截图、录屏和一键灭屏需要桌面应用。": { "en": "Screenshots, screen recording, and turning off the display require the desktop app.", "es": "Las capturas, la grabación y el apagado de pantalla requieren la aplicación de escritorio." },
  "关闭显示器？": { "en": "Turn off the display?", "es": "¿Apagar la pantalla?" },
  "确认灭屏": { "en": "Turn off display", "es": "Apagar pantalla" },
  "显示器将关闭，正在运行的任务会继续。移动鼠标或按键即可亮屏。": { "en": "The display will turn off and running tasks will continue. Move the mouse or press a key to turn the display back on.", "es": "La pantalla se apagará y las tareas en curso continuarán. Mueve el ratón o pulsa una tecla para volver a encenderla." },
  "关闭显示器并保持电脑运行。移动鼠标或按键可亮屏。": { "en": "Turn off the display and keep the computer awake. Move the mouse or press a key to turn the display back on.", "es": "Apaga la pantalla y mantiene el equipo activo. Mueve el ratón o pulsa una tecla para volver a encenderla." },
  "灭屏失败：{0}": { "en": "Could not turn off the display: {0}", "es": "No se pudo apagar la pantalla: {0}" },
  "Windows 未确认屏幕已关闭": { "en": "Windows did not confirm that the display turned off", "es": "Windows no confirmó que la pantalla se apagara" },
  "一键灭屏仅支持 Windows": { "en": "Turning off the display is only supported on Windows", "es": "Solo se puede apagar la pantalla en Windows" },
  "停止并保存": {
    "en": "Stop and save",
    "es": "Detener y guardar"
  },
  "返回工具列表": {
    "en": "Back to tools",
    "es": "Volver a herramientas"
  },
  "‹ 工具": {
    "en": "‹ Tools",
    "es": "‹ Herramientas"
  },
  "截图与录屏": {
    "en": "Screenshots and recordings",
    "es": "Capturas y grabaciones"
  },
  "完成后再选择保存位置；取消保存会保留在待保存列表。": {
    "en": "Choose a save location after capture. Canceling keeps the result in Pending saves.",
    "es": "Elige dónde guardar al terminar. Si cancelas, el resultado queda en Pendientes."
  },
  "录屏倒计时": {
    "en": "Recording countdown",
    "es": "Cuenta atrás"
  },
  "录屏帧率": {
    "en": "Recording frame rate",
    "es": "Fotogramas por segundo"
  },
  "录屏显示鼠标指针（Windows）": {
    "en": "Show mouse pointer in recordings (Windows)",
    "es": "Mostrar cursor al grabar (Windows)"
  },
  "默认保存目录": {
    "en": " save folder",
    "es": ": carpeta de guardado"
  },
  "每次选择保存位置": {
    "en": "Choose a location each time",
    "es": "Elegir ubicación cada vez"
  },
  "选择保存目录": {
    "en": "Choose save folder",
    "es": "Elegir carpeta"
  },
  "恢复系统默认目录": {
    "en": "Reset to system default folder",
    "es": "Restablecer carpeta predeterminada"
  },
  "截图": {
    "en": "Screenshot",
    "es": "Captura"
  },
  "录屏": {
    "en": "Recording",
    "es": "Grabación"
  },
  "{0} 秒": {
    "en": "{0} seconds",
    "es": "{0} segundos"
  },
  "待保存 ·": {
    "en": "Pending saves ·",
    "es": "Pendientes ·"
  },
  "先预览，再另存。未保存的结果下次打开仍可找回。": {
    "en": "Preview, then save a copy. Pending results remain available after restarting.",
    "es": "Previsualiza y guarda una copia. Los resultados pendientes se conservan al reiniciar."
  },
  "待保存截图": {
    "en": "Pending screenshot",
    "es": "Captura pendiente"
  },
  "录屏预览": {
    "en": "Recording preview",
    "es": "Vista previa de grabación"
  },
  "另存": {
    "en": "Save as",
    "es": "Guardar como"
  },
  "删除草稿": {
    "en": "Delete draft",
    "es": "Eliminar borrador"
  },
  "收起详情": {
    "en": "Hide details",
    "es": "Ocultar detalles"
  },
  "查看详情": {
    "en": "View details",
    "es": "Ver detalles"
  },
  "输入算式": {
    "en": "Enter an expression",
    "es": "Introduce una operación"
  },
  "计算算式": {
    "en": "Math expression",
    "es": "Operación matemática"
  },
  "支持括号、百分比；按 Enter 计算，Esc 清空。": {
    "en": "Supports parentheses and percentages. Enter calculates; Esc clears.",
    "es": "Admite paréntesis y porcentajes. Enter calcula; Esc borra."
  },
  "退格": {
    "en": "Backspace",
    "es": "Retroceso"
  },
  "清空": {
    "en": "Clear",
    "es": "Borrar"
  },
  "切换正负": {
    "en": "Change sign",
    "es": "Cambiar signo"
  },
  "计算历史": {
    "en": "Calculation history",
    "es": "Historial de cálculos"
  },
  "捕获时暂时最小化小助手": {
    "en": "Minimize Assistant during capture",
    "es": "Minimizar el asistente durante la captura"
  },
  "桌面框选 → 标注 → 完成后保存": {
    "en": "Select area → Annotate → Save",
    "es": "Seleccionar área → Anotar → Guardar"
  },
  "选择区域 → 倒计时 → 录制 → 完成后保存": {
    "en": "Select area → Countdown → Record → Save",
    "es": "Seleccionar área → Cuenta atrás → Grabar → Guardar"
  },
  "显示器": {
    "en": "Display",
    "es": "Pantalla"
  },
  "正在读取屏幕信息…": {
    "en": "Loading displays…",
    "es": "Cargando pantallas…"
  },
  "当前平台通过系统选择屏幕或窗口。区域录屏和桌面悬浮控制条暂限 Windows。": {
    "en": "Use the system picker to select a screen or window. Region recording and floating controls currently require Windows.",
    "es": "Usa el selector del sistema para elegir una pantalla o ventana. La grabación por área y los controles flotantes requieren Windows."
  },
  "结束录制并预览": {
    "en": "Stop recording and preview",
    "es": "Detener y previsualizar"
  },
  "已暂停": {
    "en": "Paused",
    "es": "En pausa"
  },
  "继续录制": {
    "en": "Resume recording",
    "es": "Reanudar grabación"
  },
  "暂停录制": {
    "en": "Pause recording",
    "es": "Pausar grabación"
  },
  "正在捕获…": {
    "en": "Capturing…",
    "es": "Capturando…"
  },
  "开始截图": {
    "en": "Take screenshot",
    "es": "Tomar captura"
  },
  "选择录制区域": {
    "en": "Select recording area",
    "es": "Seleccionar área de grabación"
  },
  "支持选区调整、画笔、箭头、形状、文字、马赛克、序号、撤销与复制。": {
    "en": "Adjust selection, draw, add arrows, shapes, text, mosaic or numbers; undo and copy.",
    "es": "Ajusta el área, dibuja, añade flechas, formas, texto, mosaico o números; deshaz y copia."
  },
  "{0} 秒倒计时 · {1} FPS · 无声录制。可通过悬浮控制条或托盘结束。": {
    "en": "{0}s countdown · {1} FPS · No audio. Stop via the floating controls or system tray.",
    "es": "Cuenta atrás de {0}s · {1} FPS · Sin audio. Detén desde los controles flotantes o la bandeja."
  },
  "最近截图预览": {
    "en": "Latest screenshot preview",
    "es": "Vista previa de la última captura"
  },
  "打开文件夹": {
    "en": "Open folder",
    "es": "Abrir carpeta"
  },
  "快捷键已保存并生效": {
    "en": "Shortcut saved and active",
    "es": "Atajo guardado y activo"
  },
  "快捷键已停用": {
    "en": "Shortcut disabled",
    "es": "Atajo desactivado"
  },
  "选择默认保存目录": {
    "en": "Choose default save folder",
    "es": "Elegir carpeta predeterminada"
  },
  "删除这份未保存的截图或录屏？此操作无法撤销。": {
    "en": "Delete this unsaved capture or recording? This cannot be undone.",
    "es": "¿Eliminar esta captura o grabación sin guardar? No se puede deshacer."
  },
  "请按 Ctrl、Alt、Shift 或 Win/⌘ 加字母、数字等组合键": {
    "en": "Press Ctrl, Alt, Shift or Win/⌘ with a letter, number or other key",
    "es": "Pulsa Ctrl, Alt, Shift o Win/⌘ junto con una letra, número u otra tecla"
  },
  "保存{0}": {
    "en": "Save {0}",
    "es": "Guardar {0}"
  },
  "已保留在待保存列表": {
    "en": "Kept in Pending saves",
    "es": "Conservado en Pendientes"
  },
  "截图已固定到桌面，可拖动、另存或关闭": {
    "en": "Screenshot pinned to desktop. Drag, save or close it.",
    "es": "Captura fijada al escritorio. Puedes arrastrarla, guardarla o cerrarla."
  },
  "没有读取到屏幕画面": {
    "en": "No screen image received",
    "es": "No se recibió ninguna imagen de pantalla"
  },
  "截图生成失败": {
    "en": "Screenshot generation failed",
    "es": "No se pudo generar la captura"
  },
  "当前系统 WebView 不支持屏幕捕获，请更新系统及 WebView 后重试": {
    "en": "This WebView does not support screen capture. Update your system and WebView.",
    "es": "Este WebView no admite capturas. Actualiza el sistema y WebView."
  },
  "屏幕选择已取消或权限未允许；请允许屏幕录制后重试。": {
    "en": "Screen selection canceled or permission denied. Allow screen recording and try again.",
    "es": "Selección cancelada o permiso denegado. Permite la grabación e inténtalo de nuevo."
  },
  "当前系统 WebView 不支持视频编码": {
    "en": "This WebView does not support video encoding",
    "es": "Este WebView no admite codificación de vídeo"
  },
  "当前系统没有可用的视频编码器": {
    "en": "No video encoder available",
    "es": "No hay codificador de vídeo disponible"
  },
  "{0} 秒后开始录制": {
    "en": "Recording starts in {0} seconds",
    "es": "La grabación comienza en {0} segundos"
  },
  "磁盘写入速度过慢，录制已停止": {
    "en": "Disk writes are too slow. Recording stopped.",
    "es": "El disco escribe demasiado lento. Se detuvo la grabación."
  },
  "录屏编码失败": {
    "en": "Video encoding failed",
    "es": "Error de codificación de vídeo"
  },
  "录制完成，可预览后另存": {
    "en": "Recording finished. Preview and save a copy.",
    "es": "Grabación terminada. Previsualiza y guarda una copia."
  },
  "请等待录屏保存完成后再退出": {
    "en": "Wait for the recording to finish saving before quitting",
    "es": "Espera a que se guarde la grabación antes de salir"
  },
  "录屏保存失败：{0}": {
    "en": "Could not save recording: {0}",
    "es": "No se pudo guardar la grabación: {0}"
  },
  "请先完成当前保存操作": {
    "en": "Finish the current save operation first",
    "es": "Termina primero el guardado actual"
  },
  "请等待生成或配置操作结束后再修改模型": {
    "en": "Wait for generation or configuration to finish before changing models",
    "es": "Espera a que termine la generación o configuración antes de cambiar de modelo"
  },
  "上次生成已中断，可重试": {
    "en": "Previous generation was interrupted. You can retry.",
    "es": "La generación anterior se interrumpió. Puedes reintentar."
  },
  "读取 AI 数据失败：{0}": {
    "en": "Could not load AI data: {0}",
    "es": "No se pudieron cargar los datos de IA: {0}"
  },
  "移除引用": {
    "en": "Remove reference",
    "es": "Quitar referencia"
  },
  "当前模型": {
    "en": "Model",
    "es": "Modelo"
  },
  "请先在设置中添加模型": {
    "en": "Add a model in Settings first",
    "es": "Añade un modelo en Ajustes"
  },
  "正在读取 AI 数据…": {
    "en": "Loading AI data…",
    "es": "Cargando datos de IA…"
  },
  "输入问题…": {
    "en": "Ask a question…",
    "es": "Escribe una pregunta…"
  },
  "AI 消息": {
    "en": "AI message",
    "es": "Mensaje de IA"
  },
  "发送至已配置服务 ·": {
    "en": "Sent to configured service ·",
    "es": "Enviado al servicio configurado ·"
  },
  "· 不自动读取其他资料": {
    "en": "· No automatic access to other data",
    "es": "· Sin acceso automático a otros datos"
  },
  "AI 助手": {
    "en": "AI Assistant",
    "es": "Asistente de IA"
  },
  "历史": {
    "en": "History",
    "es": "Historial"
  },
  "还没有会话": {
    "en": "No conversations yet",
    "es": "Aún no hay conversaciones"
  },
  "你": {
    "en": "You",
    "es": "Tú"
  },
  "正在思考…": {
    "en": "Thinking…",
    "es": "Pensando…"
  },
  "复制": {
    "en": "Copy",
    "es": "Copiar"
  },
  "另存为笔记": {
    "en": "Save as note",
    "es": "Guardar como nota"
  },
  "提取事项": {
    "en": "Extract items",
    "es": "Extraer asuntos"
  },
  "今天需要什么帮助？": {
    "en": "How can I help today?",
    "es": "¿En qué puedo ayudarte hoy?"
  },
  "整理笔记、解释截图，或者直接聊聊。": {
    "en": "Organize notes, explain screenshots, or just chat.",
    "es": "Organiza notas, explica capturas o conversa."
  },
  "在下方引用笔记或添加图片，只有选中的内容会随会话发送。": {
    "en": "Reference notes or add images below. Only selected content is sent with the conversation.",
    "es": "Añade notas o imágenes abajo. Solo se envía el contenido seleccionado con la conversación."
  },
  "重试上次请求": {
    "en": "Retry last request",
    "es": "Reintentar solicitud"
  },
  "选择要引用的笔记": {
    "en": "Choose a note to reference",
    "es": "Elige una nota como referencia"
  },
  "引用笔记": {
    "en": "Reference note",
    "es": "Añadir nota"
  },
  "添加图片": {
    "en": "Add image",
    "es": "Añadir imagen"
  },
  "停止生成": {
    "en": "Stop generation",
    "es": "Detener generación"
  },
  "发送": {
    "en": "Send",
    "es": "Enviar"
  },
  "请先在设置中配置 AI": {
    "en": "Configure AI in Settings first",
    "es": "Configura la IA en Ajustes"
  },
  "AI 模型": {
    "en": "AI models",
    "es": "Modelos de IA"
  },
  "可保存多个模型，点击「使用」选中一个。聊天、笔记和截图使用当前选中的模型。": {
    "en": "Save multiple models and click Use to select one. Chat, notes and screenshots use the selected model.",
    "es": "Guarda varios modelos y pulsa Usar para elegir uno. El chat, las notas y las capturas usan el modelo seleccionado."
  },
  "服务预设": {
    "en": "Service preset",
    "es": "Servicio predefinido"
  },
  "配置名称": {
    "en": "Configuration name",
    "es": "Nombre de configuración"
  },
  "例如：日常问答、截图识别": {
    "en": "e.g. Daily chat, image analysis",
    "es": "Ej.: Chat diario, análisis de imágenes"
  },
  "服务地址": {
    "en": "Service URL",
    "es": "URL del servicio"
  },
  "https://服务地址/v1": {
    "en": "https://service-url/v1",
    "es": "https://url-del-servicio/v1"
  },
  "模型 ID": {
    "en": "Model ID",
    "es": "ID del modelo"
  },
  "填写服务提供的模型 ID，可自定义": {
    "en": "Enter the model ID; custom values supported",
    "es": "Introduce el ID del modelo; admite valores personalizados"
  },
  "API 密钥": {
    "en": "API key",
    "es": "Clave API"
  },
  "所选模型支持图片": {
    "en": "This model supports images",
    "es": "Este modelo admite imágenes"
  },
  "默认翻译语言": {
    "en": "Default translation language",
    "es": "Idioma predeterminado de traducción"
  },
  "保存配置": {
    "en": "Save configuration",
    "es": "Guardar configuración"
  },
  "预设可修改；可用模型与图片能力以服务账号为准。更换地址后请重新填写密钥。新增模型需分别设置密钥。": {
    "en": "Presets are editable. Available models and image support depend on your account. Re-enter the key after changing URLs. Each new configuration needs its own key.",
    "es": "Puedes editar los ajustes. Los modelos y las imágenes dependen de tu cuenta. Introduce la clave de nuevo al cambiar la URL. Cada configuración necesita su propia clave."
  },
  "密钥保存在系统凭据库。聊天及附件保存在本机；切换服务后发送消息，会将当前会话上下文和引用资料发送给所选服务。连接测试只发送一条测试消息。": {
    "en": "Keys are stored in the system credential vault. Chats and attachments stay locally. Sending after switching services shares the current conversation and references with the selected service. Connection tests send only a test message.",
    "es": "Las claves se guardan en el almacén de credenciales. Chats y adjuntos se guardan localmente. Al enviar tras cambiar de servicio, se comparte la conversación y sus referencias con el servicio elegido. Las pruebas solo envían un mensaje de prueba."
  },
  "＋ 添加模型": {
    "en": "＋ Add model",
    "es": "＋ Añadir modelo"
  },
  "当前": {
    "en": "Active",
    "es": "Activo"
  },
  " · 支持图片": {
    "en": " · Images supported",
    "es": " · Admite imágenes"
  },
  "使用": {
    "en": "Use",
    "es": "Usar"
  },
  "还没有模型，选择下方预设或填写自定义服务后保存。": {
    "en": "No models yet. Choose a preset below or enter a custom service, then save.",
    "es": "Aún no hay modelos. Elige un servicio predefinido o introduce uno personalizado y guarda."
  },
  "编辑模型": {
    "en": "Edit model",
    "es": "Editar modelo"
  },
  "添加模型": {
    "en": "Add model",
    "es": "Añadir modelo"
  },
  "常用模型": {
    "en": "Suggested models",
    "es": "Modelos sugeridos"
  },
  "选择预设或在下方自定义": {
    "en": "Choose a preset or enter a custom ID below",
    "es": "Elige un modelo o introduce un ID personalizado abajo"
  },
  "已保存在系统凭据库；留空保留": {
    "en": "Stored in credential vault; leave blank to keep",
    "es": "Guardada en el almacén; deja vacío para conservar"
  },
  "填写此配置的密钥；本地免密服务可留空": {
    "en": "Enter a key; local services may not need one",
    "es": "Introduce una clave; los servicios locales pueden no necesitarla"
  },
  "保存并测试": {
    "en": "Save and test",
    "es": "Guardar y probar"
  },
  "移除已保存密钥": {
    "en": "Remove saved key",
    "es": "Eliminar clave guardada"
  },
  "清空聊天记录和附件": {
    "en": "Clear chats and attachments",
    "es": "Borrar chats y adjuntos"
  },
  "整理内容": {
    "en": "Organize",
    "es": "Organizar"
  },
  "提炼摘要": {
    "en": "Summarize",
    "es": "Resumir"
  },
  "继续聊": {
    "en": "Continue chat",
    "es": "Continuar chat"
  },
  "解释截图": {
    "en": "Explain screenshot",
    "es": "Explicar captura"
  },
  "翻译文字": {
    "en": "Translate text",
    "es": "Traducir texto"
  },
  "提取文字": {
    "en": "Extract text",
    "es": "Extraer texto"
  },
  "请在设置中配置并启用支持图片的 AI 模型。": {
    "en": "Configure an image-capable model and enable images in Settings.",
    "es": "Configura un modelo compatible con imágenes y activa las imágenes en Ajustes."
  },
  "AI 结果": {
    "en": "AI result",
    "es": "Resultado de IA"
  },
  "重试": {
    "en": "Retry",
    "es": "Reintentar"
  },
  "替换原文": {
    "en": "Replace original",
    "es": "Reemplazar original"
  },
  "撤销替换": {
    "en": "Undo replacement",
    "es": "Deshacer reemplazo"
  },
  "事项候选": {
    "en": "Suggested items",
    "es": "Asuntos sugeridos"
  },
  "已添加": {
    "en": "Added",
    "es": "Añadido"
  },
  "没有提取到明确事项。": {
    "en": "No actionable items found.",
    "es": "No se encontraron asuntos concretos."
  },
  "添加勾选项": {
    "en": "Add selected",
    "es": "Añadir seleccionadas"
  },
  "地址已变更，请填写此服务的密钥": {
    "en": "URL changed; enter the key for this service",
    "es": "URL modificada; introduce la clave de este servicio"
  },
  "AI 数据正在加载或清理，请稍候": {
    "en": "AI data is loading or being cleared. Please wait.",
    "es": "Los datos de IA se están cargando o borrando. Espera."
  },
  "请输入问题或添加资料": {
    "en": "Enter a question or add a reference",
    "es": "Escribe una pregunta o añade una referencia"
  },
  "请等待生成结束或停止后再修改模型配置": {
    "en": "Wait for generation to finish or stop it before editing models",
    "es": "Espera a que termine la generación o detenla antes de editar modelos"
  },
  "AI 配置已保存": {
    "en": "AI configuration saved",
    "es": "Configuración de IA guardada"
  },
  "正在保存或测试 AI 配置，请稍候": {
    "en": "Saving or testing AI configuration. Please wait.",
    "es": "Guardando o probando la configuración. Espera."
  },
  "请先在设置中配置 AI 服务": {
    "en": "Configure an AI service in Settings first",
    "es": "Configura un servicio de IA en Ajustes"
  },
  "图片对话": {
    "en": "Image conversation",
    "es": "Conversación con imágenes"
  },
  "已停止生成": {
    "en": "Generation stopped",
    "es": "Generación detenida"
  },
  "保存会话失败：{0}": {
    "en": "Could not save conversation: {0}",
    "es": "No se pudo guardar la conversación: {0}"
  },
  "AI 数据尚未加载完成": {
    "en": "AI data has not finished loading",
    "es": "Los datos de IA aún se están cargando"
  },
  "正在清理聊天记录，请稍候": {
    "en": "Clearing chat history. Please wait.",
    "es": "Borrando historial. Espera."
  },
  "删除模型配置「{0}」及其当前地址的密钥？聊天记录会保留。": {
    "en": "Delete model configuration “{0}” and its key for the current URL? Chats will remain.",
    "es": "¿Eliminar la configuración «{0}» y la clave de su URL actual? Los chats se conservarán."
  },
  "删除模型配置": {
    "en": "Delete model configuration",
    "es": "Eliminar configuración del modelo"
  },
  "请等待当前操作完成": {
    "en": "Wait for the current operation to finish",
    "es": "Espera a que termine la operación actual"
  },
  "删除此会话及其附件？": {
    "en": "Delete this conversation and its attachments?",
    "es": "¿Eliminar esta conversación y sus adjuntos?"
  },
  "删除 AI 会话": {
    "en": "Delete AI conversation",
    "es": "Eliminar conversación de IA"
  },
  "清空全部 AI 聊天记录与附件？已保存的笔记和事项会保留。": {
    "en": "Clear all AI chats and attachments? Saved notes and items will remain.",
    "es": "¿Borrar todos los chats de IA y sus adjuntos? Las notas y asuntos guardadas se conservarán."
  },
  "清空 AI 历史": {
    "en": "Clear AI history",
    "es": "Borrar historial de IA"
  },
  "连接测试成功（图片能力需用实际截图验证）": {
    "en": "Connection test passed. Verify image support with an actual screenshot.",
    "es": "Prueba de conexión correcta. Verifica las imágenes con una captura real."
  },
  "笔记：{0}": {
    "en": "Note: {0}",
    "es": "Nota: {0}"
  },
  "请配置支持图片的模型": {
    "en": "Configure a model that supports images",
    "es": "Configura un modelo compatible con imágenes"
  },
  "图片": {
    "en": "Images",
    "es": "Imágenes"
  },
  "笔记 · {0}": {
    "en": "Note · {0}",
    "es": "Nota · {0}"
  },
  "笔记原文": {
    "en": "Original note",
    "es": "Nota original"
  },
  "截图分析": {
    "en": "Screenshot analysis",
    "es": "Análisis de captura"
  },
  "已复制": {
    "en": "Copied",
    "es": "Copiado"
  },
  "已另存为笔记": {
    "en": "Saved as a note",
    "es": "Guardado como nota"
  },
  "待提取内容": {
    "en": "Content to extract",
    "es": "Contenido para extraer"
  },
  "请先勾选事项": {
    "en": "Select items first",
    "es": "Selecciona asuntos primero"
  },
  "已添加 {0} 个事项": {
    "en": "Added {0} items",
    "es": "Se añadieron {0} asuntos"
  },
  "已替换原文，可在结果下方撤销": {
    "en": "Original replaced. Undo is available below the result.",
    "es": "Original reemplazado. Puedes deshacer debajo del resultado."
  },
  "已恢复原文": {
    "en": "Original restored",
    "es": "Original restaurado"
  },
  "每次最多引用 4 份资料": {
    "en": "Up to 4 references per message",
    "es": "Máximo 4 referencias por mensaje"
  },
  "输入文字，Ctrl+Enter 确认": {
    "en": "Enter text; Ctrl+Enter to confirm",
    "es": "Escribe texto; Ctrl+Enter para confirmar"
  },
  "继续": {
    "en": "Resume",
    "es": "Reanudar"
  },
  "最大化": {"en":"Maximize","es":"Maximizar"},
  "启动窗口模式": { en: "Window mode on startup", es: "Modo de ventana al iniciar" },
  "最大化模式": { en: "Maximized", es: "Maximizada" },
  "窗口模式": { en: "Windowed", es: "En ventana" },
  "选择后立即生效。标题栏的最大化和还原不影响下次启动。": { en: "Applies immediately. Maximizing or restoring from the title bar won’t change how the app starts.", es: "Se aplica de inmediato. Maximizar o restaurar desde la barra de título no cambia el modo de inicio." },
  "切换窗口模式失败：{0}": { en: "Could not switch window mode: {0}", es: "No se pudo cambiar el modo de ventana: {0}" },
  "还原窗口": {"en":"Restore window","es":"Restaurar ventana"},
  "全屏": {"en":"Full screen","es":"Pantalla completa"},
  "上次选区": {
    "en": "Last selection",
    "es": "Última selección"
  },
  "上次": {
    "en": "Previous",
    "es": "Anterior"
  },
  "标注颜色": {
    "en": "Annotation color",
    "es": "Color de anotación"
  },
  "线条粗细": {
    "en": "Line width",
    "es": "Grosor de línea"
  },
  "细": {
    "en": "Thin",
    "es": "Fina"
  },
  "中": {
    "en": "Medium",
    "es": "Media"
  },
  "粗": {
    "en": "Thick",
    "es": "Gruesa"
  },
  "撤销 Ctrl+Z": {
    "en": "Undo Ctrl+Z",
    "es": "Deshacer Ctrl+Z"
  },
  "重做 Ctrl+Shift+Z": {
    "en": "Redo Ctrl+Shift+Z",
    "es": "Rehacer Ctrl+Shift+Z"
  },
  "固定到桌面": {
    "en": "Pin to desktop",
    "es": "Fijar al escritorio"
  },
  "复制图片 Ctrl+C": {
    "en": "Copy image Ctrl+C",
    "es": "Copiar imagen Ctrl+C"
  },
  "取消 Esc": {
    "en": "Cancel Esc",
    "es": "Cancelar Esc"
  },
  "倒计时后开始录制": {
    "en": "Start recording after countdown",
    "es": "Grabar después de la cuenta atrás"
  },
  "完成标注并保存 Enter": {
    "en": "Finish and save Enter",
    "es": "Terminar y guardar Enter"
  },
  "开始录制": {
    "en": "Start recording",
    "es": "Iniciar grabación"
  },
  "完成": {
    "en": "Done",
    "es": "Listo"
  },
  "框选录制区域 · 拖动内部移动，边缘调整 · Enter 开始 · Esc 取消": {
    "en": "Select recording area · Drag inside to move, edges to resize · Enter to start · Esc to cancel",
    "es": "Selecciona el área · Arrastra dentro para mover, bordes para ajustar · Enter inicia · Esc cancela"
  },
  "拖动框选 · V 调整选区 · Ctrl+Z 撤销 · Enter 完成 · Esc 取消": {
    "en": "Drag to select · V adjust · Ctrl+Z undo · Enter finish · Esc cancel",
    "es": "Arrastra para seleccionar · V ajusta · Ctrl+Z deshace · Enter termina · Esc cancela"
  },
  "请先框选区域": {
    "en": "Select an area first",
    "es": "Selecciona un área primero"
  },
  "生成图片失败": {
    "en": "Image generation failed",
    "es": "No se pudo generar la imagen"
  },
  "准备录制 · Esc 返回选区": {
    "en": "Ready to record · Esc returns to selection",
    "es": "Listo para grabar · Esc vuelve a la selección"
  },
  "正在生成截图…": {
    "en": "Generating screenshot…",
    "es": "Generando captura…"
  },
  "图片已复制，可以继续编辑或完成保存": {
    "en": "Image copied. Keep editing or finish saving.",
    "es": "Imagen copiada. Sigue editando o termina de guardar."
  },
  "拖动控制条": {
    "en": "Drag controls",
    "es": "Arrastrar controles"
  },
  "录制时长": {
    "en": "Recording duration",
    "es": "Duración de grabación"
  },
  "暂停": {
    "en": "Pause",
    "es": "Pausar"
  },
  "结束": {
    "en": "Stop",
    "es": "Detener"
  },
  "正在准备屏幕画面…": {
    "en": "Preparing screen image…",
    "es": "Preparando imagen de pantalla…"
  },
  "打开截图失败：{0}，按 Esc 取消": {
    "en": "Could not open screenshot: {0}. Press Esc to cancel.",
    "es": "No se pudo abrir la captura: {0}. Pulsa Esc para cancelar."
  },
  "取消置顶": {
    "en": "Unpin window",
    "es": "Liberar ventana"
  },
  "固定置顶": {
    "en": "Keep on top",
    "es": "Mantener encima"
  },
  "截图-{0}.png": {
    "en": "Screenshot-{0}.png",
    "es": "Captura-{0}.png"
  },
  "保存贴图": {
    "en": "Save pinned image",
    "es": "Guardar imagen fijada"
  },
  "界面语言": {
    "en": "Interface language",
    "es": "Idioma de la interfaz"
  },
  "选择后立即生效，下次启动会保留": {
    "en": "Applies immediately and is remembered next time",
    "es": "Se aplica al instante y se conserva al reiniciar"
  },
  "保存语言设置失败：{0}": {
    "en": "Could not save language: {0}",
    "es": "No se pudo guardar el idioma: {0}"
  },
  "桌面小助手": {
    "en": "Desktop Assistant",
    "es": "Asistente de escritorio"
  },
  "新对话": {
    "en": "New chat",
    "es": "Nuevo chat"
  },
  "计算器": {
    "en": "Calculator",
    "es": "Calculadora"
  },
  "AI 聊天与内容助手": {
    "en": "AI chat and content assistant",
    "es": "Chat de IA y asistente de contenido"
  },
  "自定义": {
    "en": "Custom",
    "es": "Personalizado"
  },
  "国内": {
    "en": "China",
    "es": "China"
  },
  "国外": {
    "en": "International",
    "es": "Internacional"
  },
  "本机模型": {
    "en": "Local models",
    "es": "Modelos locales"
  },
  "自定义服务": {
    "en": "Custom service",
    "es": "Servicio personalizado"
  },
  "通义千问 · 阿里云百炼": {
    "en": "Qwen · Alibaba Cloud",
    "es": "Qwen · Alibaba Cloud"
  },
  "Kimi · 月之暗面": {
    "en": "Kimi · Moonshot",
    "es": "Kimi · Moonshot"
  },
  "智谱 GLM": {
    "en": "Zhipu GLM",
    "es": "Zhipu GLM"
  },
  "豆包 · 火山方舟": {
    "en": "Doubao · Volcengine",
    "es": "Doubao · Volcengine"
  },
  "硅基流动": {
    "en": "SiliconFlow",
    "es": "SiliconFlow"
  },
  "腾讯混元 · TokenHub": {
    "en": "Tencent Hunyuan · TokenHub",
    "es": "Tencent Hunyuan · TokenHub"
  },
  "百度文心 · 千帆": {
    "en": "Baidu ERNIE · Qianfan",
    "es": "Baidu ERNIE · Qianfan"
  },
  "填写支持流式 Chat Completions 的服务地址与模型 ID。": {
    "en": "Enter a streaming Chat Completions URL and model ID.",
    "es": "Introduce una URL de Chat Completions en streaming y un ID de modelo."
  },
  "使用 DeepSeek 开放平台的 API 密钥。": {
    "en": "Use a DeepSeek API key.",
    "es": "Usa una clave API de DeepSeek."
  },
  "默认北京地域；其他地域或工作空间请替换为控制台提供的兼容地址。": {
    "en": "Defaults to Beijing. Use the console URL for other regions or workspaces.",
    "es": "Predeterminado: Pekín. Usa la URL de la consola para otras regiones o espacios."
  },
  "使用 Kimi 开放平台 API 密钥。": {
    "en": "Use a Kimi platform API key.",
    "es": "Usa una clave API de la plataforma Kimi."
  },
  "此处为标准 API；Coding Plan 的密钥和专属地址不同。": {
    "en": "Standard API endpoint. Coding Plan uses a separate key and URL.",
    "es": "API estándar. Coding Plan usa una clave y URL distintas."
  },
  "填写已开通的模型 ID 或推理接入点 ep-…；此处为标准 API 地址。": {
    "en": "Enter an enabled model ID or ep-… endpoint. This is the standard API URL.",
    "es": "Introduce un ID habilitado o endpoint ep-…. Esta es la URL de la API estándar."
  },
  "使用开放平台 API 密钥；订阅套餐请按对应文档修改地址。": {
    "en": "Use a platform API key. For subscriptions, use the URL in your plan documentation.",
    "es": "Usa una clave de la plataforma. Para suscripciones, consulta la URL en la documentación del plan."
  },
  "模型 ID 包含组织前缀，请以账号可用模型列表为准。": {
    "en": "Include the organization prefix in the model ID. Check your available models.",
    "es": "Incluye el prefijo de organización en el ID. Consulta los modelos disponibles de tu cuenta."
  },
  "默认广州地域，填写 TokenHub 控制台已开通的模型 ID。": {
    "en": "Defaults to Guangzhou. Enter a model ID enabled in TokenHub.",
    "es": "Predeterminado: Cantón. Introduce un ID habilitado en TokenHub."
  },
  "填写千帆模型列表中的 model 值；使用 API Key 鉴权。": {
    "en": "Enter the model value from the Qianfan list. Uses API key authentication.",
    "es": "Introduce el valor model de la lista de Qianfan. Autenticación con clave API."
  },
  "使用 OpenAI API 密钥；ChatGPT 订阅不等同于 API 额度。": {
    "en": "Use an OpenAI API key. ChatGPT subscriptions do not include API credits.",
    "es": "Usa una clave API de OpenAI. Las suscripciones a ChatGPT no incluyen créditos de API."
  },
  "使用官方 OpenAI 兼容接口和工作空间级 API 密钥。": {
    "en": "Uses the official OpenAI-compatible endpoint and a workspace API key.",
    "es": "Usa el endpoint oficial compatible con OpenAI y una clave API de espacio de trabajo."
  },
  "使用 Google AI Studio 的 Gemini API 密钥。": {
    "en": "Use a Gemini API key from Google AI Studio.",
    "es": "Usa una clave API de Gemini de Google AI Studio."
  },
  "使用旧版 Chat Completions 兼容接口；不包含 Responses 专属能力。": {
    "en": "Uses legacy Chat Completions compatibility; Responses-only features are not included.",
    "es": "Usa la compatibilidad con Chat Completions heredada; no incluye funciones exclusivas de Responses."
  },
  "使用 Mistral Studio 的 API 密钥。": {
    "en": "Use a Mistral Studio API key.",
    "es": "Usa una clave API de Mistral Studio."
  },
  "填写 Groq 控制台当前可用的模型 ID。": {
    "en": "Enter a model ID currently available in the Groq console.",
    "es": "Introduce un ID disponible actualmente en la consola de Groq."
  },
  "填写平台完整模型 ID；图片能力按实际模型开启。": {
    "en": "Enter the full model ID. Enable images only for supported models.",
    "es": "Introduce el ID completo. Activa las imágenes solo para modelos compatibles."
  },
  "先启动 Ollama，填写已下载的模型名称。本机服务通常无需密钥。": {
    "en": "Start Ollama and enter a downloaded model name. Local services usually need no key.",
    "es": "Inicia Ollama e introduce un modelo descargado. Los servicios locales normalmente no necesitan clave."
  },
  "先在 LM Studio 启动服务，填写已加载的模型 ID。": {
    "en": "Start the LM Studio server and enter a loaded model ID.",
    "es": "Inicia el servidor de LM Studio e introduce el ID de un modelo cargado."
  },
  "选区 (V)": {
    "en": "Selection (V)",
    "es": "Selección (V)"
  },
  "画笔 (P)": {
    "en": "Pen (P)",
    "es": "Lápiz (P)"
  },
  "箭头 (A)": {
    "en": "Arrow (A)",
    "es": "Flecha (A)"
  },
  "矩形 (R)": {
    "en": "Rectangle (R)",
    "es": "Rectángulo (R)"
  },
  "椭圆 (O)": {
    "en": "Ellipse (O)",
    "es": "Elipse (O)"
  },
  "文字 (T)": {
    "en": "Text (T)",
    "es": "Texto (T)"
  },
  "马赛克 (M)": {
    "en": "Mosaic (M)",
    "es": "Mosaico (M)"
  },
  "序号 (N)": {
    "en": "Number (N)",
    "es": "Número (N)"
  },
  "截图贴图": {
    "en": "Pinned screenshot",
    "es": "Captura fijada"
  },
  "固定到桌面的截图": {
    "en": "Screenshot pinned to desktop",
    "es": "Captura fijada al escritorio"
  },
  "贴图操作": {
    "en": "Image actions",
    "es": "Acciones de imagen"
  },
  "另存截图": {
    "en": "Save screenshot as",
    "es": "Guardar captura como"
  },
  "关闭贴图 Esc": {
    "en": "Close image Esc",
    "es": "Cerrar imagen Esc"
  },
  "正在加载截图…": {
    "en": "Loading screenshot…",
    "es": "Cargando captura…"
  },
  "添加{0}": {
    "en": "Add {0}",
    "es": "Añadir {0}"
  },
  "编辑{0}": {
    "en": "Edit {0}",
    "es": "Editar {0}"
  },
  "搜索{0}…": {
    "en": "Search {0}…",
    "es": "Buscar {0}…"
  },
  "{0}的更多操作": {
    "en": "More actions for {0}",
    "es": "Más acciones de {0}"
  },
  "{0}快捷键": {
    "en": "{0} shortcut",
    "es": "Atajo de {0}"
  },
  "保存{0}快捷键": {
    "en": "Save {0} shortcut",
    "es": "Guardar atajo de {0}"
  },
  "停用{0}快捷键": {
    "en": "Disable {0} shortcut",
    "es": "Desactivar atajo de {0}"
  },
  "{0}默认保存目录": {
    "en": "Default folder for {0}",
    "es": "Carpeta predeterminada de {0}"
  },
  "项目与应用的路径属于各自的电脑。以后开启同步后，可在“{0}”上绑定此档案并添加入口。": {
    "en": "Paths belong to each computer. When sync is available, link this profile on “{0}” and add shortcuts.",
    "es": "Las rutas pertenecen a cada equipo. Cuando haya sincronización, vincula este perfil en «{0}» y añade accesos."
  },
  "算式过长": {
    "en": "Expression too long",
    "es": "Operación demasiado larga"
  },
  "请输入算式": {
    "en": "Enter an expression",
    "es": "Introduce una operación"
  },
  "仅支持数字、括号和四则运算": {
    "en": "Only numbers, parentheses and basic arithmetic are supported",
    "es": "Solo se admiten números, paréntesis y operaciones básicas"
  },
  "计算结果超出范围": {
    "en": "Result out of range",
    "es": "Resultado fuera de rango"
  },
  "括号或符号嵌套过多": {
    "en": "Too many nested parentheses or signs",
    "es": "Demasiados paréntesis o signos anidados"
  },
  "括号不匹配": {
    "en": "Unmatched parentheses",
    "es": "Paréntesis sin pareja"
  },
  "算式不完整": {
    "en": "Incomplete expression",
    "es": "Operación incompleta"
  },
  "不能除以零": {
    "en": "Cannot divide by zero",
    "es": "No se puede dividir entre cero"
  },
  "请输入模型名称": {
    "en": "Enter a model ID",
    "es": "Introduce un ID de modelo"
  },
  "请输入有效的模型服务地址": {
    "en": "Enter a valid service URL",
    "es": "Introduce una URL de servicio válida"
  },
  "模型配置不存在，请重新选择": {
    "en": "Model configuration no longer exists. Select another.",
    "es": "La configuración ya no existe. Selecciona otra."
  },
  "请输入有效的翻译语言": {
    "en": "Enter a valid translation language",
    "es": "Introduce un idioma de traducción válido"
  },
  "配置名称需为 1～80 字": {
    "en": "Configuration name must be 1–80 characters",
    "es": "El nombre debe tener entre 1 y 80 caracteres"
  },
  "无法保存密钥到系统凭据库": {
    "en": "Could not save the key in the system credential vault",
    "es": "No se pudo guardar la clave en el almacén de credenciales"
  },
  "系统凭据库不可用": {
    "en": "System credential vault unavailable",
    "es": "Almacén de credenciales no disponible"
  },
  "翻译文字（AI）": { "en": "Translate text (AI)", "es": "Traducir texto (IA)" },
  "自动翻译截图文字": { "en": "Translate screenshot text automatically", "es": "Traducir texto de capturas automáticamente" },
  "需要 AI 模型": { "en": "Requires an AI model", "es": "Requiere un modelo de IA" },
  "将识别文字发送到当前 AI 模型：中文译成英文，英文译成中文。需启用 AI 并选中模型。": { "en": "Send recognized text to the selected AI model: Chinese to English, English to Chinese. Enable AI and select a model first.", "es": "Envía el texto al modelo de IA seleccionado: chino a inglés e inglés a chino. Activa IA y selecciona un modelo." },
  "译文": { "en": "Translation", "es": "Traducción" },
  "复制译文": { "en": "Copy translation", "es": "Copiar traducción" },
  "重试翻译": { "en": "Retry translation", "es": "Reintentar traducción" },
  "正在翻译…": { "en": "Translating…", "es": "Traduciendo…" },
  "翻译失败：{0}": { "en": "Translation failed: {0}", "es": "Error de traducción: {0}" },
  "文字过长，请缩小截图选区后翻译": { "en": "Too much text. Select a smaller area to translate.", "es": "Demasiado texto. Selecciona un área más pequeña para traducir." },
  "请先在设置中选择一个 AI 模型": { "en": "Select an AI model in Settings first", "es": "Selecciona primero un modelo de IA en Ajustes" },
  "识别文字": { "en": "Recognize text", "es": "Reconocer texto" },
  "关闭文字识别": { "en": "Close text recognition", "es": "Cerrar reconocimiento de texto" },
  "未识别到文字，可调整选区后重新识别": { "en": "No text found. Adjust the selection and try again.", "es": "No se encontró texto. Ajusta la selección e inténtalo de nuevo." },
  "自动识别截图文字": { "en": "Recognize screenshot text automatically", "es": "Reconocer texto de capturas automáticamente" },
  "开启后框选即识别；关闭后点击截图工具栏的「识别文字」。": { "en": "When enabled, recognize after selecting a region. Otherwise, use Recognize text in the capture toolbar.", "es": "Si está activado, reconoce al seleccionar una región. Si no, usa Reconocer texto en la barra de captura." },
  "AI 功能已启用": { "en": "AI features enabled", "es": "Funciones de IA activadas" },
  "识别文字（本地）": { "en": "Recognized text · offline", "es": "Texto reconocido · sin conexión" },
  "复制文字": { "en": "Copy text", "es": "Copiar texto" },
  "重新识别": { "en": "Retry OCR", "es": "Reintentar OCR" },
  "正在本地识别文字…": { "en": "Recognizing text locally…", "es": "Reconociendo texto localmente…" },
  "截图中的文字": { "en": "Text in screenshot", "es": "Texto de la captura" },
  "本地文字识别失败：{0}": { "en": "Local text recognition failed: {0}", "es": "Error de reconocimiento local: {0}" },
  "文字已复制": { "en": "Text copied", "es": "Texto copiado" },
  "设置文件（JSON）": { "en": "Settings file (JSON)", "es": "Archivo de ajustes (JSON)" },
  "可直接编辑 settings.json，修正后重新加载即可生效。": { "en": "Edit settings.json directly, then reload to apply your changes.", "es": "Edita settings.json y vuelve a cargar para aplicar los cambios." },
  "配置文件有误，当前使用默认配置": { "en": "Invalid settings file. Default settings are in use.", "es": "Archivo de ajustes inválido. Se usan los valores predeterminados." },
  "原文件已保留，修正后重新加载。": { "en": "Your file is preserved. Fix it, then reload.", "es": "Se conserva tu archivo. Corrígelo y vuelve a cargar." },
  "部分设置将在当前任务结束后重新加载时生效": { "en": "Some settings need to be reloaded after the current task finishes.", "es": "Algunos ajustes se aplicarán al recargar tras finalizar la tarea actual." },
  "编辑 JSON": { "en": "Edit JSON", "es": "Editar JSON" },
  "外部编辑器打开": { "en": "External editor", "es": "Editor externo" },
  "重新加载": { "en": "Reload", "es": "Recargar" },
  "保存前校验 JSON 语法、字段类型和配置值。": { "en": "JSON syntax, field types and values are checked before saving.", "es": "Se validan la sintaxis JSON, los tipos y los valores antes de guardar." },
  "JSON 设置内容": { "en": "JSON settings content", "es": "Contenido de ajustes JSON" },
  "查看默认配置": { "en": "View defaults", "es": "Ver valores predeterminados" },
  "格式化": { "en": "Format", "es": "Formatear" },
  "校验并保存": { "en": "Validate and save", "es": "Validar y guardar" },
  "正在校验…": { "en": "Validating…", "es": "Validando…" },
  "配置格式正确，可以保存": { "en": "Settings are valid and ready to save", "es": "Los ajustes son válidos y se pueden guardar" },
  "JSON 修改尚未保存，确定关闭吗？": { "en": "JSON changes are not saved. Close anyway?", "es": "Los cambios JSON no se han guardado. ¿Cerrar de todos modos?" },
  "JSON 设置已保存": { "en": "JSON settings saved", "es": "Ajustes JSON guardados" },
  "另存为本地图片 Ctrl+S": {
    "en": "Save image as… Ctrl+S",
    "es": "Guardar imagen como… Ctrl+S"
  },
  "请使用 .png 文件扩展名": {
    "en": "Use the .png file extension",
    "es": "Usa la extensión de archivo .png"
  },
  "图片已保存到：{0}": {
    "en": "Image saved to: {0}",
    "es": "Imagen guardada en: {0}"
  },
  "截图保存失败：{0}": {
    "en": "Could not save screenshot: {0}",
    "es": "No se pudo guardar la captura: {0}"
  },
  "快捷键 {0} 注册失败，请检查组合键是否被其他程序使用：{1}": {
    "en": "Could not register shortcut {0}. Check whether another app uses it: {1}",
    "es": "No se pudo registrar el atajo {0}. Comprueba si otra aplicación lo usa: {1}"
  },
  "无法释放原快捷键 {0}：{1}": {
    "en": "Could not release previous shortcut {0}: {1}",
    "es": "No se pudo liberar el atajo anterior {0}: {1}"
  },
  "快捷键设置保存失败：{0}": {
    "en": "Could not save shortcut settings: {0}",
    "es": "No se pudo guardar la configuración de atajos: {0}"
  },
  "；恢复原快捷键时出错，请重启应用：{0}": {
    "en": "; Could not restore the previous shortcut. Restart the app: {0}",
    "es": "; No se pudo restaurar el atajo anterior. Reinicia la aplicación: {0}"
  },
  "截图与录屏快捷键不能相同": {
    "en": "Screenshot and recording shortcuts must be different",
    "es": "Los atajos de captura y grabación deben ser diferentes"
  },
  "正在保存快捷键，请稍候": {
    "en": "Saving shortcuts, please wait",
    "es": "Guardando atajos, espera un momento"
  },
  "请使用 Ctrl、Alt、Shift 或 Win/⌘ 搭配字母、数字、功能键等组合": {
    "en": "Combine Ctrl, Alt, Shift or Win/⌘ with a letter, number or function key",
    "es": "Combina Ctrl, Alt, Shift o Win/⌘ con una letra, un número o una tecla de función"
  },
  "截图后自动显示识别文字": { "en": "Show recognized text after capture", "es": "Mostrar texto reconocido tras capturar" },
  "截图后自动显示译文": { "en": "Translate and show results after capture", "es": "Traducir y mostrar resultados tras capturar" },
  "需先开启自动提取文字。开启后自动翻译识别结果并显示译文，需要启用 AI 并配置模型。": { "en": "Enable automatic text recognition first. Then translate and display the recognized text automatically; AI and a configured model are required.", "es": "Activa primero el reconocimiento automático de texto. Después traduce y muestra los resultados automáticamente; requiere IA y un modelo configurado." },
  "开启后自动提取并显示文字。关闭时同时关闭自动翻译，仍可从截图工具栏手动识别文字。": { "en": "Automatically recognize and show text after capture. Turning this off also turns off automatic translation. Manual recognition remains available in the screenshot toolbar.", "es": "Reconoce y muestra texto automáticamente. Al desactivarlo también se desactiva la traducción automática. Puedes seguir reconociendo texto manualmente desde la barra de captura." },
  "开启后自动显示识别原文，可在面板内点击「翻译」。关闭后，通过工具栏的「识别文字」手动打开。": { "en": "Automatically show recognized text, with a Translate button in the panel. When off, open it manually with Recognize text in the toolbar.", "es": "Muestra el texto reconocido con un botón Traducir en el panel. Si se desactiva, ábrelo con Reconocer texto en la barra." },
  "开启后自动翻译并显示译文，不会连带打开识别原文；关闭后可点击工具栏的「翻译」。仅发送识别文字，中文译英文、英文译中文，需启用 AI 并选中模型。": { "en": "Automatically translate and show the translation without opening the source text. When off, click Translate in the toolbar. Only recognized text is sent to the selected AI model, translating between Chinese and English. AI must be enabled and a model selected.", "es": "Traduce y muestra la traducción sin abrir el texto original. Si se desactiva, pulsa Traducir en la barra. Solo se envía el texto reconocido al modelo de IA seleccionado para traducir entre chino e inglés. Requiere activar la IA y seleccionar un modelo." },
  "正在准备录制…": { "en": "Preparing recording…", "es": "Preparando la grabación…" },
  "还没有模型，点击「添加模型」开始配置。": { "en": "No models yet. Click Add model to get started.", "es": "Aún no hay modelos. Pulsa Añadir modelo para empezar." },
  "模型修改尚未保存，确定放弃修改吗？": { "en": "Discard unsaved model changes?", "es": "¿Descartar los cambios del modelo sin guardar?" },
  "关闭模型配置": { "en": "Close model configuration", "es": "Cerrar configuración del modelo" },
  "选择模型": { "en": "Choose a model", "es": "Elegir un modelo" },
  "请先获取模型列表": { "en": "Fetch the model list first", "es": "Obtén primero la lista de modelos" },
  "已获取 {0} 个模型，点击输入框右侧箭头选择。": { "en": "Fetched {0} models. Use the arrow beside an input to choose one.", "es": "Se obtuvieron {0} modelos. Usa la flecha junto al campo para elegir uno." },
  "模型映射": { "en": "Model mappings", "es": "Asignaciones de modelos" },
  "显示名称便于辨认，实际模型用于请求。选择一条作为此配置的当前模型，保存后生效。": { "en": "Names are for display; requests use the actual model. Select one for this configuration and save to apply.", "es": "El nombre se muestra en pantalla; las solicitudes usan el modelo real. Selecciona uno y guarda para aplicar." },
  "添加映射": { "en": "Add mapping", "es": "Añadir asignación" },
  "一键设置": { "en": "Quick setup", "es": "Configuración rápida" },
  "正在获取…": { "en": "Fetching…", "es": "Obteniendo…" },
  "获取模型列表": { "en": "Fetch models", "es": "Obtener modelos" },
  "一键设置会补入当前服务的常用模型，保留已有映射。": { "en": "Quick setup adds this provider's model presets and keeps existing mappings.", "es": "La configuración rápida añade modelos predefinidos del proveedor y conserva las asignaciones existentes." },
  "使用此模型": { "en": "Use this model", "es": "Usar este modelo" },
  "显示名称": { "en": "Display name", "es": "Nombre visible" },
  "实际模型": { "en": "Actual model", "es": "Modelo real" },
  "服务返回的模型": { "en": "Models from this service", "es": "Modelos de este servicio" },
  "搜索模型": { "en": "Search models", "es": "Buscar modelos" },
  "添加所选模型": { "en": "Add selected models", "es": "Añadir modelos seleccionados" },
  "模型列表不保证图片能力，请按服务说明设置。每个配置最多 50 条映射。": { "en": "The list does not confirm image support; check the provider's documentation. Up to 50 mappings per configuration.", "es": "La lista no confirma compatibilidad con imágenes; consulta al proveedor. Máximo 50 asignaciones por configuración." },
  "没有匹配的模型，可手动添加映射。": { "en": "No matching models. You can add mappings manually.", "es": "No hay modelos coincidentes. Puedes añadir asignaciones manualmente." },
  "模型映射最多添加 50 条": { "en": "Up to 50 model mappings are allowed", "es": "Se permiten hasta 50 asignaciones de modelos" },
  "模型映射名称须为 1～80 字符且不能重复": { "en": "Mapping names must be unique and contain 1–80 characters", "es": "Los nombres deben ser únicos y tener entre 1 y 80 caracteres" },
  "实际模型须为 1～200 字符且不能重复或包含控制字符": { "en": "Actual models must be unique, contain 1–200 characters and no control characters", "es": "Los modelos reales deben ser únicos, tener entre 1 y 200 caracteres y no incluir caracteres de control" },
  "请在模型映射中选中一个模型": { "en": "Select a model in the mappings", "es": "Selecciona un modelo en las asignaciones" },
  "模型列表格式不兼容，请手动添加模型映射": { "en": "Unsupported model list format. Add mappings manually.", "es": "Formato de lista incompatible. Añade las asignaciones manualmente." },
  "获取模型列表认证失败，请检查 API 密钥和访问权限": { "en": "Model list authentication failed. Check the API key and permissions.", "es": "Falló la autenticación. Revisa la clave API y los permisos." },
  "该服务不支持模型列表接口，请手动添加模型映射": { "en": "This service does not support listing models. Add mappings manually.", "es": "El servicio no permite listar modelos. Añade las asignaciones manualmente." },
  "获取模型列表失败，请检查服务状态或稍后重试": { "en": "Could not fetch models. Check the service status or try again later.", "es": "No se pudieron obtener los modelos. Revisa el servicio o inténtalo más tarde." },
  "模型列表过大，请手动添加模型映射": { "en": "The model list is too large. Add mappings manually.", "es": "La lista es demasiado grande. Añade las asignaciones manualmente." },
  "翻译": { "en": "Translate", "es": "Traducir" },
  "关闭结果": { "en": "Close results", "es": "Cerrar resultados" },
  "正在读取截图文字…": { "en": "Reading screenshot text…", "es": "Leyendo el texto de la captura…" },
  "连接失败或超时，请检查服务地址和网络": {
    "en": "Connection failed or timed out. Check the URL and network.",
    "es": "La conexión falló o agotó el tiempo. Revisa la URL y la red."
  },
  "{0} 秒倒计时": {"en":"{0}s countdown","es":"Cuenta atrás de {0}s"},
  "无声录制": {"en":"No audio","es":"Sin audio"},
  "停止录制": {"en":"Stop recording","es":"Detener grabación"},
  "截图设置": {"en":"Screenshot settings","es":"Ajustes de captura"},
  "录屏设置": {"en":"Recording settings","es":"Ajustes de grabación"},
  "关于": {"en":"About","es":"Acerca de"},
  "收起导航文字": { en: "Hide navigation labels", es: "Ocultar etiquetas de navegación" },
  "展开导航文字": { en: "Show navigation labels", es: "Mostrar etiquetas de navegación" },
  "主导航": {"en":"Main navigation","es":"Navegación principal"},
  "录屏已暂停": {"en":"Recording paused","es":"Grabación pausada"},
  "录屏进行中": {"en":"Recording in progress","es":"Grabación en curso"},
  "当前没有录屏": {"en":"No active recording","es":"No hay grabación activa"},
  "提醒时间：{0}": {"en":"Reminder time: {0}","es":"Hora del recordatorio: {0}"},
  "版本号": {"en":"Version","es":"Versión"},
  "暂不可用": {"en":"Unavailable","es":"No disponible"},
  "维护者": {"en":"Maintainer","es":"Responsable"},
  "开源许可": {"en":"License","es":"Licencia"},
  "项目仓库": {"en":"Repository","es":"Repositorio"},
  "记录事项与笔记，管理项目和应用，随手截图、录屏与设置提醒。": {"en":"Keep items and notes, manage projects and apps, capture your screen, and set reminders.","es":"Guarda asuntos y notas, organiza proyectos y aplicaciones, captura y graba la pantalla y programa recordatorios."},
  "操作小助手": {"en": "Operate Assistant", "es": "Operar el asistente"},
  "可创建事项、笔记、提醒及调用截图录屏": {"en": "Create items, notes and reminders, or capture your screen", "es": "Crea asuntos, notas y recordatorios, o captura y graba la pantalla"},
  "正在执行": {"en": "Running", "es": "En curso"},
  "等待框选操作": {"en": "Waiting for selection", "es": "Esperando selección"},
  "已完成": {"en": "Completed", "es": "Completado"},
  "执行失败": {"en": "Failed", "es": "Falló"},
  "已取消": {"en": "Cancelled", "es": "Cancelado"},
  "结果待确认": {"en": "Result unconfirmed", "es": "Resultado sin confirmar"},
  "本机操作记录": {"en": "Local action log", "es": "Registro de acciones locales"},
  "请在原生界面完成框选；图片和视频不会自动发送给 AI。": {"en": "Finish selecting in the native window. Images and videos are not sent to AI automatically.", "es": "Completa la selección en la ventana nativa. Las imágenes y vídeos no se envían a la IA automáticamente."},
  "操作可能已提交，请检查对应列表或录屏状态。": {"en": "The action may have been submitted. Check the relevant list or recording status.", "es": "La acción podría haberse enviado. Revisa la lista o el estado de grabación."},
  "已读取此前操作结果，未重复执行": {"en": "Previous result restored; action was not repeated", "es": "Resultado anterior recuperado; la acción no se repitió"},
  "创建事项": {"en": "Create item", "es": "Crear asunto"},
  "创建提醒": {"en": "Create reminder", "es": "Crear recordatorio"},
  "调用截图": {"en": "Open screenshot", "es": "Abrir captura"},
  "开始录屏": {"en": "Start recording", "es": "Iniciar grabación"},
  "暂停录屏": {"en": "Pause recording", "es": "Pausar grabación"},
  "继续录屏": {"en": "Resume recording", "es": "Reanudar grabación"},
  "停止录屏": {"en": "Stop recording", "es": "Detener grabación"},
  "查询录屏状态": {"en": "Recording status", "es": "Estado de grabación"},
  "本机操作": {"en": "Local action", "es": "Acción local"},
  "截图已复制": {"en": "Screenshot copied", "es": "Captura copiada"},
  "截图已保存": {"en": "Screenshot saved", "es": "Captura guardada"},
  "截图已固定到桌面": {"en": "Screenshot pinned to desktop", "es": "Captura fijada en el escritorio"},
  "录屏已停止，请到录屏页保存": {"en": "Recording stopped. Save it from the recording page.", "es": "Grabación detenida. Guárdala desde la página de grabación."},
  "已取消操作": {"en": "Action cancelled", "es": "Acción cancelada"},
  "操作结果已更新": {"en": "Action result updated", "es": "Resultado de la acción actualizado"},
  "录屏已开始": {"en": "Recording started", "es": "Grabación iniciada"},
  "服务拒绝了工具调用请求，请检查模型是否支持工具调用，或关闭“操作小助手”后重试聊天": {"en": "The service rejected this tool request. Check tool support or turn off Operate Assistant to continue chatting.", "es": "El servicio rechazó la solicitud de herramienta. Comprueba su compatibilidad o desactiva Operar el asistente para seguir chateando."},
  "录屏已停止并完成封装，请在录屏页预览并选择保存位置": {"en": "Recording stopped and finalized. Preview and save it from the recording page.", "es": "Grabación detenida y finalizada. Previsualízala y guárdala desde la página de grabación."},
  "恢复默认设置": {"en":"Restore default settings","es":"Restaurar ajustes predeterminados"},
  "数据备份与迁移": {"en":"Backup and restore","es":"Copia de seguridad y restauración"},
  "事项图片以 PNG 保存在本地 todo-images 文件夹。导出的 ZIP 包含数据库和图片，可直接导入。设置文件和系统凭据另行保存。": {"en":"Task images are saved locally as PNG files in todo-images. Import the exported ZIP directly to restore the database and images. Settings and system credentials are stored separately.","es":"Las imágenes de tareas se guardan en formato PNG en la carpeta local todo-images. Importa el ZIP directamente para restaurar la base de datos y las imágenes. Los ajustes y las credenciales del sistema se guardan aparte."},
  "小助手备份（ZIP）": {"en":"Assistant backup (ZIP)","es":"Copia de seguridad del asistente (ZIP)"},
  "小助手备份": {"en":"Assistant backup","es":"Copia de seguridad del asistente"},
  "事项图片不是有效的 PNG": {"en":"Invalid PNG attachment","es":"Archivo PNG no válido"},
  "事项图片文件名无效": {"en":"Invalid task image filename","es":"Nombre de imagen no válido"},
  "事项图片目录无效": {"en":"Invalid task image folder","es":"Carpeta de imágenes no válida"},
  "压缩包中没有小助手数据库": {"en":"No Assistant database found in the archive","es":"No hay una base de datos del asistente en el archivo"},
  "备份中的数据库格式无效": {"en":"Invalid database format in backup","es":"Formato de base de datos no válido en la copia"},
  "备份中的数据库大小不符": {"en":"Database size mismatch in backup","es":"El tamaño de la base de datos no coincide con el de la copia"},
  "SQLite 数据库": {"en":"SQLite database","es":"Base de datos SQLite"},
  "导出数据": {"en":"Export data","es":"Exportar datos"},
  "导入数据": {"en":"Import data","es":"Importar datos"},
  "数据已导出": {"en":"Data exported","es":"Datos exportados"},
  "确认导入并退出": {"en":"Confirm import and quit","es":"Confirmar importación y salir"},
  "备份包含 {0} 个事项、{1} 条笔记和 {2} 张事项图片。下次启动将先备份当前数据库，再用所选备份替换它。确认后应用会退出，请从桌面或开始菜单重新打开。": {"en":"This backup contains {0} items, {1} notes, and {2} item images. The next launch will back up the current database and replace it with the selected backup. The app will quit after you confirm. Open it again from its normal launcher.","es":"Esta copia contiene {0} asuntos, {1} notas y {2} imágenes de asuntos. Al volver a abrir, se guardará una copia de la base de datos actual y se sustituirá por la elegida. La aplicación se cerrará al confirmar. Vuelve a abrirla desde su acceso habitual."},
  "导入失败，当前数据已保留：{0}": {"en":"Import failed. The current data was kept: {0}","es":"La importación falló. Se conservaron los datos actuales: {0}"},
  "数据已导入，原数据库已备份": {"en":"Data imported. The original database was backed up.","es":"Datos importados. Se guardó una copia de la base de datos original."},
  "立即备份": {"en":"Back up now","es":"Crear copia ahora"},
  "打开图片文件夹": {"en":"Open image folder","es":"Abrir carpeta de imágenes"},
  "打开备份文件夹": {"en":"Open backup folder","es":"Abrir carpeta de copias"},
  "已备份数据库": {"en":"Database backed up","es":"Copia de la base de datos realizada"},
  "恢复默认": {"en":"Restore defaults","es":"Restaurar valores"},
  "恢复窗口、语言、事项日期显示、功能显示和截图录屏偏好，保留业务数据与 AI 配置。": {"en":"Reset window, language, item date display, feature visibility and capture preferences. Keep your data and AI configuration.","es":"Restablece la ventana, el idioma, las fechas de asuntos, la visibilidad de funciones y las preferencias de captura. Conserva tus datos y la configuración de IA."},
  "恢复窗口大小、语言、事项日期显示、功能顺序、置顶、开机启动、快捷键及截图录屏偏好？事项、笔记、项目、应用、提醒、历史记录及 AI 配置会保留。": {"en":"Reset window size, language, item date display, feature order, always on top, autostart, shortcuts and capture preferences? Items, notes, projects, apps, reminders, history and AI configuration will be kept.","es":"¿Restablecer el tamaño de ventana, el idioma, las fechas de asuntos, el orden de funciones, el primer plano, el inicio automático, los atajos y la captura? Se conservarán asuntos, notas, proyectos, aplicaciones, recordatorios, historial y configuración de IA."},
  "已恢复默认设置": {"en":"Default settings restored","es":"Ajustes predeterminados restaurados"},
  "常规设置": {"en":"General","es":"General"},
  "高级设置": {"en":"Advanced","es":"Avanzado"},
  "设置分类": {"en":"Settings categories","es":"Categorías de ajustes"},
  "返回 AI 会话": {"en": "Back to AI chats", "es": "Volver a chats de IA"},
  "原生会话": {"en":"Native chats","es":"Chats nativos"},
  "AI 协作": {"en":"AI team","es":"Equipo IA"},
  "检测中…": {"en":"Checking…","es":"Comprobando…"},
  "已登录": {"en":"Signed in","es":"Sesión iniciada"},
  "未确认登录": {"en":"Sign-in unverified","es":"Acceso sin verificar"},
  "正在检测本机 AI，请稍后再发送": {"en":"Checking local AI. Please try again shortly.","es":"Comprobando la IA local. Inténtalo en un momento."},
  "请先在 Codex 中登录，再重新检测": {"en":"Sign in to Codex and check again.","es":"Inicia sesión en Codex y vuelve a comprobar."},
  "请先在 Claude Code 中登录或配置认证，再重新检测": {"en":"Sign in or configure authentication in Claude Code, then check again.","es":"Inicia sesión o configura la autenticación en Claude Code y vuelve a comprobar."},
  "无法确认登录状态": {"en":"Unable to verify sign-in","es":"No se pudo verificar la sesión"},
  "Codex 版本与配置不兼容，请清空联系人程序路径后重新检测或更新 Codex": {"en":"Incompatible Codex configuration. Clear the executable path and check again, or update Codex.","es":"Configuración incompatible. Borra la ruta del ejecutable y vuelve a comprobar o actualiza Codex."},
  "Codex 项目与会话": {"en":"Codex projects and chats","es":"Proyectos y chats de Codex"},
  "最近聊天": {"en":"Recent chats","es":"Chats recientes"},
  "搜索结果": {"en":"Search results","es":"Resultados de búsqueda"},
  "继续对话": {"en":"Continue a chat","es":"Continuar un chat"},
  "终端模式": {"en":"Terminal","es":"Terminal"},
  "聊天模式": {"en":"Chat","es":"Chat"},
  "已编辑 {0} 个文件": {"en":"Files edited ({0})","es":"Archivos editados ({0})"},
  "再显示 {0} 个文件": {"en":"Show {0} more","es":"Mostrar {0} más"},
  "文件变更": {"en":"File changes","es":"Cambios de archivos"},
  "查看变更": {"en":"View changes","es":"Ver cambios"},
  "执行命令": {"en":"Run command","es":"Ejecutar comando"},
  "放弃未发送的消息？": {"en":"Discard the unsent message?","es":"¿Descartar el mensaje sin enviar?"},
  "加载更早消息": {"en":"Load earlier messages","es":"Cargar mensajes anteriores"},
  "给 Codex 发消息…": {"en":"Message Codex…","es":"Enviar un mensaje a Codex…"},
  "补充要求…": {"en":"Add instructions…","es":"Añadir instrucciones…"},
  "请在桌面端处理此请求": {"en":"Use the desktop app for this request","es":"Usa la aplicación de escritorio para esta solicitud"},
  "更多项目": {"en":"More projects","es":"Más proyectos"},
  "收起项目": {"en":"Show fewer projects","es":"Mostrar menos proyectos"},
  "在此项目中新建对话": {"en":"New chat in this project","es":"Nuevo chat en este proyecto"},
  "正在连接…": {"en":"Connecting…","es":"Conectando…"},
  "正在加载…": {"en":"Loading…","es":"Cargando…"},
  "加载更多": {"en":"Load more","es":"Cargar más"},
  "返回当前会话": {"en":"Return to active session","es":"Volver a la sesión activa"},
  "在桌面端打开": {"en":"Open in desktop app","es":"Abrir en la aplicación de escritorio"},
  "使用 Codex 自身权限，输入 / 查看命令": {"en":"Codex permissions apply. Type / for commands.","es":"Se aplican los permisos de Codex. Escribe / para ver comandos."},
  "搜索 Codex 会话": {"en":"Search Codex chats","es":"Buscar chats de Codex"},
  "在小助手中继续本机 Codex 会话，沿用 Codex 的账号和权限。请勿在两端同时发送消息。": {"en":"Continue local chats using your Codex account and permissions. Send messages from only one client at a time.","es":"Continúa los chats locales con tu cuenta y permisos de Codex. Envía mensajes desde un solo cliente a la vez."},
  "关闭会终止此处正在运行的 Codex，已保存的对话仍可继续。": {"en":"Closing stops Codex here. You can resume saved chats later.","es":"Al cerrar, Codex se detendrá aquí. Podrás retomar los chats guardados."},
  "我": {"en": "Me", "es": "Yo"},
  "已移除的联系人": {"en": "Removed contact", "es": "Contacto eliminado"},
  "历史对话": {"en": "Previous conversation", "es": "Conversación anterior"},
  "服务已移除": {"en": "Service removed", "es": "Servicio eliminado"},
  "聊天": {"en": "Chats", "es": "Chats"},
  "通讯录": {"en": "Contacts", "es": "Contactos"},
  "添加 AI 联系人": {"en": "Add AI contact", "es": "Añadir contacto de IA"},
  "新建群组": {"en": "New group", "es": "Nuevo grupo"},
  "搜索聊天或联系人": {"en": "Search chats or contacts", "es": "Buscar chats o contactos"},
  "草稿": {"en":"Draft","es":"Borrador"},
  "上一会话": {"en":"Previous chat","es":"Chat anterior"},
  "有任务进行中": {"en": "Tasks in progress", "es": "Tareas en curso"},
  "开始聊天": {"en": "Start chatting", "es": "Iniciar chat"},
  "可使用": {"en": "Available", "es": "Disponible"},
  "需配置": {"en": "Setup needed", "es": "Requiere configuración"},
  "编辑联系人": {"en": "Edit contact", "es": "Editar contacto"},
  "暂无记录": {"en": "Nothing here yet", "es": "Aún no hay registros"},
  "未检测": {"en": "Not checked", "es": "Sin comprobar"},
  "安装": {"en": "Install", "es": "Instalar"},
  "添加为联系人": {"en": "Add as contact", "es": "Añadir como contacto"},
  "安装执行端": {"en": "Install CLI", "es": "Instalar CLI"},
  "重新检测": {"en": "Check again", "es": "Comprobar de nuevo"},
  "正在安装…": {"en": "Installing…", "es": "Instalando…"},
  "和你的 AI 一起工作": {"en": "Work with your AI", "es": "Trabaja con tu IA"},
  "从通讯录开始私聊，或创建群组安排协作任务。": {"en": "Start a private chat from Contacts, or create a group to coordinate tasks.", "es": "Inicia un chat privado desde Contactos o crea un grupo para coordinar tareas."},
  "本机 CLI 可以独立使用，无需在小助手中配置 API 密钥。": {"en": "Local CLIs work independently of API keys configured in Assistant.", "es": "Las CLI locales funcionan sin configurar claves API en el asistente."},
  "配置模型服务": {"en": "Configure model service", "es": "Configurar servicio de modelos"},
  "全部消息": {"en": "All messages", "es": "Todos los mensajes"},
  "仅看 {0}": {"en": "Only {0}", "es": "Solo {0}"},
  "已选 {0} 人": {"en": "{0} selected", "es": "{0} seleccionados"},
  "展开或收起列表": {"en": "Toggle conversation list", "es": "Mostrar u ocultar lista"},
  "{0} 位 AI 成员": {"en": "{0} AI members", "es": "{0} miembros de IA"},
  "群组设置": {"en": "Group settings", "es": "Ajustes del grupo"},
  "删除会话": {"en": "Delete conversation", "es": "Eliminar conversación"},
  "恢复全部": {"en": "Show everyone", "es": "Mostrar todos"},
  "负责人": {"en": "Lead", "es": "Responsable"},
  "加载更早的消息": {"en": "Load earlier messages", "es": "Cargar mensajes anteriores"},
  "当前筛选下没有消息": {"en": "No messages match this filter", "es": "No hay mensajes con este filtro"},
  "发送消息，开始这次协作。": {"en": "Send a message to start working together.", "es": "Envía un mensaje para empezar a colaborar."},
  "@成员分配任务；可安排完成后检查": {"en": "@ a member to assign work; arrange reviews after completion", "es": "Menciona a un miembro con @ para asignar tareas y revisiones"},
  "告诉这位 AI 要完成什么": {"en": "Tell this AI what to do", "es": "Indica a esta IA qué hacer"},
  "Enter 发送，Shift+Enter 换行": {"en": "Enter to send, Shift+Enter for a new line", "es": "Enter para enviar, Mayús+Enter para nueva línea"},
  "停止任务": {"en": "Stop tasks", "es": "Detener tareas"},
  "只看该成员": {"en": "Only show this member", "es": "Ver solo este miembro"},
  "正在执行…": {"en": "Working…", "es": "Ejecutando…"},
  "执行记录": {"en": "Activity", "es": "Actividad"},
  "协作任务": {"en": "Shared tasks", "es": "Tareas del grupo"},
  "等待 {0}": {"en": "Waiting for {0}", "es": "Esperando a {0}"},
  "停止": {"en": "Stop", "es": "Detener"},
  "重新分配": {"en": "Assign again", "es": "Asignar de nuevo"},
  "需要你的确认": {"en": "Your approval is needed", "es": "Se necesita tu aprobación"},
  "查看操作": {"en": "Inspect action", "es": "Ver operación"},
  "允许本次": {"en": "Allow once", "es": "Permitir una vez"},
  "拒绝": {"en": "Deny", "es": "Rechazar"},
  "联系人已移除": {"en": "Contact removed", "es": "Contacto eliminado"},
  "执行端尚未就绪，请配置模型或检测本机 CLI": {"en": "The agent is not ready. Configure its model or check the local CLI.", "es": "El agente no está listo. Configura su modelo o comprueba la CLI local."},
  "任务已停止": {"en": "Task stopped", "es": "Tarea detenida"},
  "执行权限": {"en": "Execution permissions", "es": "Permisos de ejecución"},
  "工作目录": {"en": "Working directory", "es": "Directorio de trabajo"},
  "需要读写项目时选择目录": {"en": "Select a directory to work with project files", "es": "Selecciona un directorio para trabajar con archivos"},
  "额外授权目录（每行一个）": {"en": "Additional directories, one per line", "es": "Directorios adicionales, uno por línea"},
  "写操作逐项确认": {"en": "Approve each write operation", "es": "Aprobar cada operación de escritura"},
  "启动任务前确认": {"en": "Approve before starting a task", "es": "Aprobar antes de iniciar una tarea"},
  "允许操作小助手工具": {"en": "Allow Assistant tools", "es": "Permitir herramientas del asistente"},
  "允许执行系统命令": {"en": "Allow shell commands", "es": "Permitir comandos del sistema"},
  "允许观察和控制桌面（Windows，需图片模型）": {"en": "Allow desktop observation and control (Windows, vision model required)", "es": "Permitir ver y controlar el escritorio (Windows, requiere modelo visual)"},
  "命令按当前系统用户运行，不提供系统级目录或网络隔离。": {"en": "Commands run as the current system user, without OS-level directory or network isolation.", "es": "Los comandos se ejecutan con el usuario actual, sin aislamiento de directorios o red a nivel del sistema."},
  "CLI 使用自身的权限机制；跟随原程序时不覆盖配置。Windows 下 Claude Code 命令没有系统沙箱。": {"en": "CLIs use their own permission mechanisms. Inherit keeps their settings. Claude Code commands on native Windows have no OS sandbox.", "es": "Las CLI usan sus propios permisos. Heredar conserva su configuración. Los comandos de Claude Code en Windows nativo no tienen aislamiento del sistema."},
  "完全访问可触及项目以外的文件与命令，范围仍受系统用户权限和执行端策略限制。": {"en": "Full access may reach files and commands outside the project, within system-user and agent policy limits.", "es": "El acceso completo puede llegar a archivos y comandos fuera del proyecto, sujeto a los permisos del usuario y del agente."},
  "联系人名称": {"en": "Contact name", "es": "Nombre del contacto"},
  "别名（逗号分隔）": {"en": "Aliases, comma-separated", "es": "Alias, separados por comas"},
  "接入类型": {"en": "Agent type", "es": "Tipo de agente"},
  "自定义 AI": {"en": "Custom AI", "es": "IA personalizada"},
  "模型服务": {"en": "Model service", "es": "Servicio de modelos"},
  "请选择": {"en": "Select", "es": "Seleccionar"},
  "模型 ID（留空使用服务默认值）": {"en": "Model ID, blank for the service default", "es": "ID del modelo, vacío para usar el predeterminado"},
  "密钥继续使用设置中的模型服务配置。": {"en": "Keys are managed in model service settings.", "es": "Las claves se gestionan en los ajustes del servicio."},
  "程序路径（留空自动检测）": {"en": "Executable path, blank to detect automatically", "es": "Ruta del ejecutable, vacío para detectar automáticamente"},
  "检测执行端": {"en": "Check CLI", "es": "Comprobar CLI"},
  "打开原程序": {"en": "Open CLI", "es": "Abrir CLI"},
  "沿用 CLI 自己的模型和认证配置，安装检测不代表账号已经可用。": {"en": "Uses the CLI's model and authentication settings. Installation detection does not verify account access.", "es": "Usa el modelo y la autenticación de la CLI. Detectar la instalación no verifica el acceso de la cuenta."},
  "角色说明": {"en": "Role instructions", "es": "Instrucciones del rol"},
  "例如：负责实现功能，完成后报告修改和测试结果。": {"en": "For example: implement features, then report changes and test results.", "es": "Por ejemplo: implementar funciones e informar de cambios y pruebas."},
  "删除联系人": {"en": "Delete contact", "es": "Eliminar contacto"},
  "群组名称": {"en": "Group name", "es": "Nombre del grupo"},
  "选择 AI 成员": {"en": "Select AI members", "es": "Seleccionar miembros de IA"},
  "请先添加 AI 联系人": {"en": "Add an AI contact first", "es": "Añade primero un contacto de IA"},
  "最多 16 位成员；未点名的消息交给默认负责人。": {"en": "Up to 16 members. Messages without a mention go to the default lead.", "es": "Hasta 16 miembros. Los mensajes sin mención se envían al responsable predeterminado."},
  "AI 联系人": {"en": "AI contact", "es": "Contacto de IA"},
  "本次会话权限": {"en": "Conversation permissions", "es": "Permisos de la conversación"},
  "仅影响当前会话": {"en": "Applies only to this conversation", "es": "Solo se aplica a esta conversación"},
  "允许这个 AI 完全访问？它可能修改项目以外的文件或执行系统命令。": {"en": "Allow this AI full access? It may modify files outside the project or run system commands.", "es": "¿Permitir acceso completo a esta IA? Podría modificar archivos fuera del proyecto o ejecutar comandos del sistema."},
  "完全访问": {"en": "Full access", "es": "Acceso completo"},
  "联系人已保存": {"en": "Contact saved", "es": "Contacto guardado"},
  "请选择 1～16 位成员": {"en": "Select 1–16 members", "es": "Selecciona entre 1 y 16 miembros"},
  "请先停止群组任务再修改成员": {"en": "Stop group tasks before changing members", "es": "Detén las tareas del grupo antes de cambiar miembros"},
  "请先停止这个联系人的任务再调整权限": {"en": "Stop this contact's tasks before changing permissions", "es": "Detén las tareas del contacto antes de cambiar permisos"},
  "未检测到安装": {"en": "Installation not found", "es": "Instalación no encontrada"},
  "从官方来源安装 {0} 命令行程序？Codex 的此安装方式需要 Node.js/npm。": {"en": "Install {0} from its official source? This Codex installation method requires Node.js/npm.", "es": "¿Instalar {0} desde su fuente oficial? Este método de instalación de Codex requiere Node.js/npm."},
  "安装完成，请在原程序中完成登录或配置": {"en": "Installed. Complete sign-in or setup in the CLI.", "es": "Instalado. Completa el inicio de sesión o la configuración en la CLI."},
  "请检查已执行的结果，再发送新任务": {"en": "Check the work already performed before sending a new task", "es": "Comprueba el trabajo realizado antes de enviar una nueva tarea"},
  "请先停止相关任务": {"en": "Stop the related tasks first", "es": "Detén primero las tareas relacionadas"},
  "删除此会话及其任务记录？已执行的文件修改会保留。": {"en": "Delete this conversation and its task history? Existing file changes will remain.", "es": "¿Eliminar la conversación y sus tareas? Los cambios realizados en archivos se conservarán."},
  "删除联系人？历史会话会保留。": {"en": "Delete the contact? Existing conversations will remain.", "es": "¿Eliminar el contacto? Se conservarán las conversaciones anteriores."},
  "原对话": {"en": "Original chat", "es": "Chat original"},
  "查看引用": {"en": "View reference", "es": "Ver referencia"},
  "请分析这份资料。": {"en": "Please analyze this material.", "es": "Analiza este material."},
  "图片引用需要接收方使用支持图片的自定义 AI；CLI 可通过任务中的文件路径读取项目图片。": {"en": "Image attachments require a custom AI with vision support. For CLIs, reference project image paths in the task.", "es": "Las imágenes adjuntas requieren una IA personalizada con visión. Para CLI, indica las rutas de las imágenes en la tarea."},
  "最多引用四份资料": {"en": "Attach up to four references", "es": "Adjunta hasta cuatro referencias"},
  "跟随原程序": {"en": "Inherit CLI settings", "es": "Heredar ajustes de CLI"},
  "只读分析": {"en": "Read-only analysis", "es": "Análisis de solo lectura"},
  "项目内操作": {"en": "Project operations", "es": "Operaciones del proyecto"},
  "等待执行": {"en": "Queued", "es": "En cola"},
  "等待确认": {"en": "Awaiting approval", "es": "Esperando aprobación"},
  "已停止": {"en": "Stopped", "es": "Detenida"},
  "前置任务未完成": {"en": "Dependency incomplete", "es": "Dependencia incompleta"},
  "上次执行已中断": {"en": "Previous run interrupted", "es": "Ejecución anterior interrumpida"},
  "AI 设置": {"en": "AI settings", "es": "Ajustes de IA"},
  "本机 AI": {"en": "Local AI", "es": "IA local"},
  "请确认": {"en": "Please confirm", "es": "Confirma la acción"},
  "确认": {"en": "Confirm", "es": "Confirmar"},
  "删除笔记": {"en": "Delete note", "es": "Eliminar nota"},
  "移除": {"en": "Remove", "es": "Quitar"},
  "放弃修改": {"en": "Discard changes", "es": "Descartar cambios"},
  "测试连通": {"en": "Test connection", "es": "Probar conexión"},
  "测试中…": {"en": "Testing…", "es": "Probando…"},
  "连接测试成功 · {0} ms；测试不会保存配置。": {"en": "Connection succeeded · {0} ms. Testing does not save this configuration.", "es": "Conexión correcta · {0} ms. La prueba no guarda esta configuración."},
  "服务错误码：{0}": {"en": "Provider error code: {0}", "es": "Código del servicio: {0}"},
  "智谱 GLM · Coding Plan": {"en": "Zhipu GLM · Coding Plan", "es": "Zhipu GLM · Coding Plan"},
  "智谱 GLM · 标准 API": {"en": "Zhipu GLM · Standard API", "es": "Zhipu GLM · API estándar"},
  "标准 API 使用开放平台余额或资源包；Coding Plan 请选择专用预设。": {"en": "The standard API uses platform credit or resource packages. Choose the dedicated preset for Coding Plan.", "es": "La API estándar usa saldo o paquetes de recursos. Para Coding Plan, elige su preajuste específico."},
  "使用 Coding Plan 的 Chat Completions 专用地址；不要填写 CC Switch 的 Anthropic 地址。": {"en": "Use the Coding Plan Chat Completions endpoint, rather than the Anthropic URL from CC Switch.", "es": "Usa el endpoint Chat Completions de Coding Plan, en lugar de la URL Anthropic de CC Switch."},
  "请检查服务地址和当前选中的实际模型。": {"en": "Check the service URL and the selected actual model ID.", "es": "Revisa la URL del servicio y el ID del modelo seleccionado."},
  "这个智谱地址是 Anthropic/Responses 通道，请选择智谱 Coding Plan 预设的 Chat Completions 地址。": {"en": "This Zhipu URL uses Anthropic/Responses. Select the Chat Completions URL in the Zhipu Coding Plan preset.", "es": "Esta URL de Zhipu usa Anthropic/Responses. Selecciona la URL Chat Completions del preajuste Coding Plan."},
  "请填写当前地址的 API 密钥；更换地址后不能沿用其他地址的已保存密钥。": {"en": "Enter the API key for this URL. Keys saved for a different URL are not reused.", "es": "Introduce la clave de esta URL. No se reutilizan claves guardadas para otras URL."},
  "服务认证失败，请核对该通道对应的密钥及账号权限。": {"en": "Authentication failed. Check the key and account permissions for this endpoint.", "es": "Falló la autenticación. Revisa la clave y los permisos de esta ruta."},
  "当前 API 通道余额不足；如果使用 Coding Plan，请选择套餐专用地址。": {"en": "This API endpoint has insufficient credit. For Coding Plan, select the plan endpoint.", "es": "Esta ruta API no tiene saldo suficiente. Para Coding Plan, selecciona la ruta del plan."},
  "当前账号或套餐额度已用完，请检查额度与重置时间。": {"en": "Account or plan quota is exhausted. Check the quota and reset time.", "es": "Se agotó la cuota de la cuenta o del plan. Revisa la cuota y la hora de reinicio."},
  "Coding Plan 套餐已到期，请检查套餐状态。": {"en": "The Coding Plan subscription has expired. Check the plan status.", "es": "La suscripción Coding Plan caducó. Revisa el estado del plan."},
  "模型不存在或当前账号无权使用，请检查实际模型 ID。": {"en": "The model is unavailable or not permitted for this account. Check the actual model ID.", "es": "El modelo no existe o la cuenta no tiene acceso. Revisa el ID real del modelo."},
  "服务地址或协议不匹配，请使用 Chat Completions 兼容地址。": {"en": "The endpoint or protocol does not match. Use a Chat Completions compatible URL.", "es": "La ruta o el protocolo no coincide. Usa una URL compatible con Chat Completions."},
  "服务拒绝了测试参数，请核对模型及接口兼容性。": {"en": "The service rejected the test parameters. Check model and API compatibility.", "es": "El servicio rechazó los parámetros de prueba. Revisa la compatibilidad del modelo y de la API."},
  "服务已响应，但没有返回有效文本；请检查模型或接口协议。": {"en": "The service responded without valid text. Check the model or API protocol.", "es": "El servicio respondió sin texto válido. Revisa el modelo o el protocolo."},
  "连接测试超过 45 秒，请检查网络或稍后重试。": {"en": "The connection test exceeded 45 seconds. Check the network or try again later.", "es": "La prueba superó los 45 segundos. Revisa la red o inténtalo más tarde."},
  "无法连接模型服务，请检查网络、代理和服务地址。": {"en": "Cannot connect to the model service. Check the network, proxy and service URL.", "es": "No se puede conectar al servicio. Revisa la red, el proxy y la URL."},
  "模型服务暂时不可用，请稍后重试。": {"en": "The model service is temporarily unavailable. Try again later.", "es": "El servicio no está disponible temporalmente. Inténtalo más tarde."},
  "连接测试已取消": {"en": "Connection test cancelled", "es": "Prueba de conexión cancelada"},
  "智谱的 Anthropic/Responses 地址不能用于 Chat Completions；Coding Plan 请使用 https://open.bigmodel.cn/api/coding/paas/v4。": {"en": "Zhipu Anthropic/Responses URLs cannot be used with Chat Completions. For Coding Plan, use https://open.bigmodel.cn/api/coding/paas/v4.", "es": "Las URL Anthropic/Responses de Zhipu no son compatibles con Chat Completions. Para Coding Plan, usa https://open.bigmodel.cn/api/coding/paas/v4."},
  "主 AI": {"en": "Primary AI", "es": "IA principal"},
  "设为主 AI": {"en": "Set as primary AI", "es": "Usar como IA principal"},
  "请先添加模型配置": {"en": "Add a model configuration first", "es": "Añade primero una configuración de modelo"},
  "用于 AI 翻译、笔记整理和截图解释，切换后自动保存。": {"en": "Used for AI translation, note organization and screenshot explanations. Changes are saved automatically.", "es": "Se usa para traducir, organizar notas y explicar capturas. Los cambios se guardan automáticamente."},
  "聊天联系人仍使用各自绑定的模型。": {"en": "Chat contacts keep their individual model bindings.", "es": "Los contactos conservan sus propios modelos vinculados."},
  "主 AI 已切换为「{0}」": {"en": "Primary AI set to “{0}”", "es": "IA principal cambiada a «{0}»"},
  "取色": {"en":"Color picker","es":"Selector de color"},
  "屏幕取色": {"en":"Screen color picker","es":"Selector de color de pantalla"},
  "选取屏幕任意位置，自动复制 HEX 色值，可直接粘贴。": {"en":"Pick anywhere on screen. The HEX color is copied automatically, ready to paste.","es":"Elige cualquier punto de la pantalla. El color HEX se copia automáticamente para pegarlo."},
  "正在取色…": {"en":"Picking…","es":"Seleccionando…"},
  "开始取色": {"en":"Pick a color","es":"Elegir color"},
  "左键确认并复制，右键或 Esc 取消。": {"en":"Left-click to copy. Right-click or press Esc to cancel.","es":"Clic izquierdo para copiar. Clic derecho o Esc para cancelar."},
  "Windows 下滚轮向上放大、向下缩小；左键复制，右键或 Esc 取消。": {"en":"On Windows, scroll up to zoom in and down to zoom out. Left-click to copy; right-click or Esc to cancel.","es":"En Windows, gira la rueda hacia arriba para ampliar y hacia abajo para reducir. Clic izquierdo para copiar; derecho o Esc para cancelar."},
  "取色失败：{0}": {"en":"Color picking failed: {0}","es":"Error al seleccionar color: {0}"},
  "复制色值": {"en":"Copy color","es":"Copiar color"},
  "最近取色": {"en":"Recent colors","es":"Colores recientes"},
  "复制 {0}": {"en":"Copy {0}","es":"Copiar {0}"},
  "已复制 {0}": {"en":"Copied {0}","es":"Copiado {0}"},
  "复制失败：{0}": {"en":"Copy failed: {0}","es":"Error al copiar: {0}"},
  "当前环境不支持屏幕取色，请使用桌面版。": {"en":"Screen color picking is unavailable here. Please use the desktop app.","es":"La selección de color no está disponible aquí. Usa la aplicación de escritorio."},
  "当前平台请使用系统取色器": {"en":"Please use the system color picker on this platform","es":"Usa el selector de color del sistema en esta plataforma"},
  "取色正在进行中": {"en":"A color picking session is already active","es":"Ya hay una selección de color en curso"},
  "请先完成当前截图或录屏": {"en":"Please finish the current screenshot or recording first","es":"Termina primero la captura o grabación actual"},
  "磁盘管理": {"en":"Disk management","es":"Administración de discos"},
  "磁盘清理": {"en":"Disk cleanup","es":"Limpieza de disco"},
  "无法读取磁盘。{0}": {"en":"Could not read drives. {0}","es":"No se pudieron leer los discos. {0}"},
  "已选 {0} 项，估算 {1}": {"en":"{0} selected, estimated {1}","es":"{0} seleccionados, {1} estimados"},
  "磁盘扫描失败。{0}": {"en":"Drive scan failed. {0}","es":"No se pudo analizar el disco. {0}"},
  "用户临时文件 · {0}。所选文件将永久删除，无法从回收站恢复。": {"en":"User temporary files · {0}. Selected files will be deleted permanently and cannot be recovered from the Recycle Bin.","es":"Archivos temporales del usuario · {0}. Los archivos seleccionados se eliminarán permanentemente y no se podrán recuperar de la Papelera."},
  "清理选中的文件？": {"en":"Clean up selected files?","es":"¿Limpiar los archivos seleccionados?"},
  "永久删除": {"en":"Delete permanently","es":"Eliminar permanentemente"},
  "清理已结束。磁盘容量暂时无法刷新。": {"en":"Cleanup finished. Drive capacity could not be refreshed.","es":"Terminó la limpieza. No se pudo actualizar la capacidad del disco."},
  "磁盘清理失败。{0}": {"en":"Disk cleanup failed. {0}","es":"No se pudo limpiar el disco. {0}"},
  "上一页": {"en":"Previous","es":"Anterior"},
  "下一页": {"en":"Next","es":"Siguiente"},
  "第 {0} / {1} 页": {"en":"Page {0} of {1}","es":"Página {0} de {1}"},
  "{0} 个文件，估算 {1}": {"en":"{0} files, estimated {1}","es":"{0} archivos, {1} estimados"},
  "此盘没有符合条件的临时文件": {"en":"No eligible temporary files on this drive","es":"No hay archivos temporales aptos en este disco"},
  "本次只列出前 {0} 个文件。清理后可再次扫描。": {"en":"Showing the first {0} files. Scan again after cleanup.","es":"Se muestran los primeros {0} archivos. Vuelve a analizarlos después de limpiar."},
  "扫描时有 {0} 个文件或目录无法读取。": {"en":"Could not read {0} files or folders during the scan.","es":"No se pudieron leer {0} archivos o carpetas durante el análisis."},
  "选择本页": {"en":"Select this page","es":"Seleccionar esta página"},
  "清理所选": {"en":"Clean selected","es":"Limpiar seleccionados"},
  "可用空间从 {0} 变为 {1}": {"en":"Free space changed from {0} to {1}","es":"El espacio libre pasó de {0} a {1}"},
  "当前无法读取清理前后的可用空间": {"en":"Free space before and after cleanup is unavailable","es":"No se pudo consultar el espacio libre antes y después de la limpieza"},
  "清理结果": {"en":"Cleanup results","es":"Resultados de la limpieza"},
  "已删除 {0} 项（{1}），跳过 {2} 项，失败 {3} 项。": {"en":"Deleted {0} ({1}), skipped {2}, failed {3}.","es":"Eliminados: {0} ({1}), omitidos: {2}, con errores: {3}."},
  "跳过和失败明细": {"en":"Skipped and failed files","es":"Archivos omitidos y con errores"},
  "正在读取磁盘…": {"en":"Reading drives…","es":"Leyendo discos…"},
  "选择磁盘": {"en":"Select drive","es":"Seleccionar disco"},
  "{0}（系统盘）": {"en":"{0} (system drive)","es":"{0} (disco del sistema)"},
  "可用 {0}": {"en":"{0} free","es":"{0} libres"},
  "总容量 {0}": {"en":"{0} total","es":"{0} en total"},
  "磁盘已用空间": {"en":"Used disk space","es":"Espacio en disco utilizado"},
  "用户临时文件": {"en":"User temporary files","es":"Archivos temporales del usuario"},
  "扫描至少 7 天未修改的 .tmp 和 .temp 文件。": {"en":"Scan .tmp and .temp files last modified at least 7 days ago.","es":"Analiza archivos .tmp y .temp modificados por última vez hace al menos 7 días."},
  "取消扫描": {"en":"Cancel scan","es":"Cancelar análisis"},
  "扫描可清理文件": {"en":"Scan for files","es":"Buscar archivos para limpiar"},
  "正在扫描用户临时文件…": {"en":"Scanning user temporary files…","es":"Analizando archivos temporales del usuario…"},
  "正在清理文件…": {"en":"Cleaning files…","es":"Limpiando archivos…"},
  "没有可读取的本地磁盘": {"en":"No readable local drives","es":"No hay discos locales disponibles"},
  "重新读取": {"en":"Refresh drives","es":"Actualizar discos"},
  "回收站": {"en":"Recycle Bin","es":"Papelera de reciclaje"},
  "打开系统回收站": { en: "Open in File Explorer", es: "Abrir en el Explorador" },
  "清空回收站": { en: "Empty Recycle Bin", es: "Vaciar papelera" },
  "还原": { en: "Restore", es: "Restaurar" },
  "还原“{0}”": { en: "Restore “{0}”", es: "Restaurar «{0}»" },
  "已还原“{0}”": { en: "Restored “{0}”", es: "Se ha restaurado «{0}»" },
  "请在系统回收站中还原该项目": { en: "Restore this item in the Windows Recycle Bin", es: "Restaura este elemento en la papelera de Windows" },
  "该项目已不在回收站中": { en: "This item is no longer in the Recycle Bin", es: "Este elemento ya no está en la papelera" },
  "已取消还原": { en: "Restore cancelled", es: "Restauración cancelada" },
  "回收站为空": { en: "The Recycle Bin is empty", es: "La papelera está vacía" },
  "原位置": { en: "Original location", es: "Ubicación original" },
  "删除时间": { en: "Date deleted", es: "Fecha de eliminación" },
  "正在更新回收站…": { en: "Updating Recycle Bin…", es: "Actualizando la papelera…" },
  "无法读取回收站：{0}": { en: "Could not read the Recycle Bin: {0}", es: "No se pudo leer la papelera: {0}" },
  "显示 {0} / {1} 项。取消筛选后可清空回收站。": { en: "Showing {0} of {1}. Clear the filter to empty the Recycle Bin.", es: "Se muestran {0} de {1}. Quita el filtro para vaciar la papelera." },
  "共 {0} 项。清空将永久删除所有驱动器回收站中的项目。": { en: "Items: {0}. Emptying the Recycle Bin permanently deletes its contents on all drives.", es: "Elementos: {0}. Al vaciar la papelera se eliminará su contenido de todas las unidades de forma permanente." },
  "所选磁盘占用 {0}": {"en":"Uses {0} on the selected drive","es":"Ocupa {0} en el disco seleccionado"},
  "在回收站中查看文件": {"en":"Review files in the Recycle Bin","es":"Revisa los archivos en la Papelera"},
  "打开回收站": {"en":"Open Recycle Bin","es":"Abrir Papelera"},
  "系统清理": {"en":"System cleanup","es":"Limpieza del sistema"},
  "使用 Windows 清理建议处理更新残留和系统文件。": {"en":"Use Windows cleanup recommendations to review update leftovers and system files.","es":"Usa las recomendaciones de Windows para revisar restos de actualizaciones y archivos del sistema."},
  "打开 Windows 存储设置": {"en":"Open Windows storage settings","es":"Abrir configuración de almacenamiento de Windows"},
  "磁盘清理正在进行": {"en":"Disk cleanup is in progress","es":"La limpieza de disco está en curso"},
  "扫描结果已失效，请重新扫描": {"en":"Scan results expired. Scan again.","es":"Los resultados han caducado. Vuelve a analizar."},
  "请选择本次扫描中的文件": {"en":"Select files from this scan","es":"Selecciona archivos de este análisis"},
  "磁盘扫描已取消": {"en":"Drive scan canceled","es":"Se canceló el análisis del disco"},
  "无法打开 Windows 页面": {"en":"Could not open Windows page","es":"No se pudo abrir la página de Windows"},
  "无效的磁盘扫描请求": {"en":"Invalid drive scan request","es":"Solicitud de análisis de disco no válida"},
  "此磁盘当前不可用": {"en":"This drive is unavailable","es":"Este disco no está disponible"},
  "文件或目录已变化": {"en":"The file or folder changed","es":"El archivo o la carpeta cambió"},
  "文件正在使用": {"en":"File in use","es":"Archivo en uso"},
  "权限不足": {"en":"Access denied","es":"Permiso denegado"},
  "Windows 无法删除此文件": {"en":"Windows could not delete this file","es":"Windows no pudo eliminar este archivo"},
  "Chrome 缓存": {"en":"Chrome cache","es":"Caché de Chrome"},
  "Edge 缓存": {"en":"Edge cache","es":"Caché de Edge"},
  "DirectX 着色器缓存": {"en":"DirectX shader cache","es":"Caché de sombreadores de DirectX"},
  "浏览器仍在运行，请完全退出后重试": {"en":"The browser is still running. Exit it completely and try again.","es":"El navegador sigue abierto. Ciérralo por completo e inténtalo de nuevo."},
  "无法确认浏览器已退出": {"en":"Could not verify that the browser has exited","es":"No se pudo comprobar si se cerró el navegador"},
  "{0}。{1}。所选文件将永久删除，无法从回收站恢复。": {"en":"{0}. {1}. Selected files will be deleted permanently and cannot be recovered from the Recycle Bin.","es":"{0}. {1}. Los archivos seleccionados se eliminarán permanentemente y no se podrán recuperar de la Papelera."},
  "查看文件": {"en":"View files","es":"Ver archivos"},
  "此盘没有符合条件的可清理文件": {"en":"No eligible files to clean on this drive","es":"No hay archivos aptos para limpiar en este disco"},
  "每类最多列出体积最大的 5,000 个文件。清理后可再次扫描。": {"en":"Each category lists up to its 5,000 largest files. Scan again after cleanup.","es":"Cada categoría muestra hasta sus 5.000 archivos más grandes. Vuelve a analizar el disco después de limpiar."},
  "清理类别": {"en":"Cleanup categories","es":"Categorías de limpieza"},
  "全部文件": {"en":"All files","es":"Todos los archivos"},
  "查看全部文件": {"en":"View all files","es":"Ver todos los archivos"},
  "可清理的文件": {"en":"Files to clean","es":"Archivos para limpiar"},
  "扫描临时文件、Chrome 和 Edge 缓存以及 DirectX 着色器缓存。": {"en":"Scan temporary files, Chrome and Edge caches, and the DirectX shader cache.","es":"Analiza archivos temporales, las cachés de Chrome y Edge y la caché de sombreadores de DirectX."},
  "正在扫描可清理文件…": {"en":"Scanning for files to clean…","es":"Buscando archivos para limpiar…"},
  "清理浏览器缓存前，请完全退出对应浏览器，包括后台进程。": {"en":"Before cleaning a browser cache, exit that browser completely, including background processes.","es":"Antes de limpiar la caché de un navegador, ciérralo por completo, incluidos sus procesos en segundo plano."},
  "Codex 缓存": {"en":"Codex cache","es":"Caché de Codex"},
  "Codex 诊断日志": {"en":"Codex diagnostic logs","es":"Registros de diagnóstico de Codex"},
  "Claude Code 缓存": {"en":"Claude Code cache","es":"Caché de Claude Code"},
  "Claude Code 诊断日志": {"en":"Claude Code diagnostic logs","es":"Registros de diagnóstico de Claude Code"},
  "查看「{0}」文件": {"en":"View files for {0}","es":"Ver archivos de {0}"},
  "扫描临时文件、浏览器和 DirectX 缓存，以及 Codex、Claude Code 的缓存和旧诊断日志。": {"en":"Scan temporary files, browser and DirectX caches, and caches and old diagnostic logs from Codex and Claude Code.","es":"Analiza archivos temporales, cachés del navegador y DirectX y las cachés y registros de diagnóstico antiguos de Codex y Claude Code."},
  "清理 AI 工具前，请完全退出对应程序及后台任务。最近 7 天的诊断日志会保留。": {"en":"Before cleaning AI tools, exit the relevant applications and background tasks. Diagnostic logs from the last 7 days are kept.","es":"Antes de limpiar herramientas de IA, cierra las aplicaciones y las tareas en segundo plano correspondientes. Se conservan los registros de diagnóstico de los últimos 7 días."},
  "Codex 仍在运行，请完全退出后重试": {"en":"Codex is still running. Exit it completely and try again.","es":"Codex sigue en ejecución. Ciérralo por completo e inténtalo de nuevo."},
  "Claude Code 仍在运行，请完全退出后重试": {"en":"Claude Code is still running. Exit it completely and try again.","es":"Claude Code sigue en ejecución. Ciérralo por completo e inténtalo de nuevo."},
  "无法确认对应程序已退出": {"en":"Could not verify that the application has exited","es":"No se pudo comprobar si se cerró la aplicación"},
  "事项图片": {"en":"Item images","es":"Imágenes del asunto"},
  "图片事项": {"en":"Item with image","es":"Asunto con imagen"},
  "新建标签": {"en":"New tag","es":"Nueva etiqueta"},
  "标签名称": {"en":"Tag name","es":"Nombre de la etiqueta"},
  "标签颜色": {"en":"Tag color","es":"Color de la etiqueta"},
  "自定义颜色": {"en":"Custom color","es":"Color personalizado"},
  "管理标签": {"en":"Manage tags","es":"Gestionar etiquetas"},
  "删除标签": {"en":"Delete tag","es":"Eliminar etiqueta"},
  "删除标签“{0}”？使用该标签的事项会保留。": {"en":"Delete the tag “{0}”? Items using it will be kept.","es":"¿Eliminar la etiqueta «{0}»? Se conservarán los asuntos que la usan."},
  "剪切": {"en":"Cut","es":"Cortar"},
  "粘贴": {"en":"Paste","es":"Pegar"},
  "压缩为 ZIP": {"en":"Compress to ZIP","es":"Comprimir en ZIP"},
  "解压 ZIP": {"en":"Extract ZIP","es":"Extraer ZIP"},
  "文件操作": {"en":"File actions","es":"Acciones de archivo"},
  "已剪切，选择目标文件夹后粘贴": {"en":"Cut. Choose a destination folder and paste.","es":"Cortado. Elige una carpeta de destino y pega."},
  "已复制，选择目标文件夹后粘贴": {"en":"Copied. Choose a destination folder and paste.","es":"Copiado. Elige una carpeta de destino y pega."},
  "已粘贴": {"en":"Pasted","es":"Pegado"},
  "解压完成": {"en":"Extraction complete","es":"Extracción completada"},
  "压缩完成": {"en":"Compression complete","es":"Compresión completada"},
  "此操作不支持链接或特殊文件": {"en":"Links and special files are unsupported for this operation","es":"Esta operación no admite enlaces ni archivos especiales"},
  "无法将文件夹粘贴到自身或其子文件夹": {"en":"A folder cannot be pasted into itself or one of its subfolders","es":"No se puede pegar una carpeta dentro de sí misma o de una subcarpeta"},
  "ZIP 包含无效的路径": {"en":"The ZIP contains an invalid path","es":"El ZIP contiene una ruta no válida"},
  "紫色": {"en":"Purple","es":"Morado"},
  "蓝色": {"en":"Blue","es":"Azul"},
  "绿色": {"en":"Green","es":"Verde"},
  "橙色": {"en":"Orange","es":"Naranja"},
  "红色": {"en":"Red","es":"Rojo"},
  "灰色": {"en":"Gray","es":"Gris"},
  "选择标签": {"en":"Choose tags","es":"Elegir etiquetas"},
  "标签（已选 {0}）": {"en":"Tags ({0} selected)","es":"Etiquetas ({0} seleccionadas)"},
  "按标签筛选": {"en":"Filter by tag","es":"Filtrar por etiqueta"},
  "全部事项": {"en":"All items","es":"Todos los asuntos"},
  "无标签": {"en":"Untagged","es":"Sin etiquetas"},
  "没有符合标签筛选的事项": {"en":"No items match this tag filter","es":"Ningun asunto coincide con este filtro"},
  "事项已添加，当前筛选未显示此项": {"en":"Item added. It is hidden by the current filter.","es":"Asunto añadido. El filtro actual la oculta."},
  "标签名称需要在 1～24 个字符之间": {"en":"Tag names must be 1 to 24 characters","es":"El nombre debe tener entre 1 y 24 caracteres"},
  "已存在同名标签": {"en":"A tag with that name already exists","es":"Ya existe una etiqueta con ese nombre"},
  "请选择可用的标签颜色": {"en":"Choose one of the available tag colors","es":"Elige uno de los colores disponibles"},
  "所选标签已失效，请重新选择": {"en":"A selected tag is no longer available. Choose tags again.","es":"Una etiqueta seleccionada ya no está disponible. Vuelve a elegir."},
  "写下事项或粘贴图片…": {"en":"Write an item or paste an image…","es":"Escribe un asunto o pega una imagen…"},
  "正在添加图片…": {"en":"Adding images…","es":"Añadiendo imágenes…"},
  "在输入框中粘贴剪贴板图片": {"en":"Paste clipboard images into the text field","es":"Pega imágenes del portapapeles en el campo de texto"},
  "请输入事项内容或粘贴图片": {"en":"Enter an item or paste an image","es":"Escribe un asunto o pega una imagen"},
  "请输入事项内容或粘贴图片，文字最多 200 个字符": {"en":"Enter up to 200 characters or paste an image","es":"Escribe hasta 200 caracteres o pega una imagen"},
  "第 {0} 张图片": {"en":"Image {0}","es":"Imagen {0}"},
  "查看 {0} 张图片": {"en":"View {0} images","es":"Ver {0} imágenes"},
  "移除图片": {"en":"Remove image","es":"Quitar imagen"},
  "移除第 {0} 张图片": {"en":"Remove image {0}","es":"Quitar imagen {0}"},
  "正在加载图片…": {"en":"Loading image…","es":"Cargando imagen…"},
  "上一张": {"en":"Previous image","es":"Imagen anterior"},
  "下一张": {"en":"Next image","es":"Imagen siguiente"},
  "每个事项最多保存 4 张图片": {"en":"Each item can have up to 4 images","es":"Cada asunto admite hasta 4 imágenes"},
  "单张事项图片不能超过 8 MB": {"en":"Each item image must be 8 MB or smaller","es":"Cada imagen del asunto debe ocupar 8 MB o menos"},
  "每个事项的图片总大小不能超过 20 MB": {"en":"Item images must total 20 MB or less","es":"Las imágenes de cada asunto deben ocupar 20 MB o menos en total"},
  "事项图片已失效，请重新打开事项": {"en":"An item image changed. Reopen the item and try again.","es":"Una imagen del asunto cambió. Vuelve a abrir el asunto e inténtalo de nuevo."},
  "这张事项图片已不存在": {"en":"This item image is no longer available","es":"Esta imagen del asunto ya no está disponible"},
  "请粘贴 PNG、JPEG、WebP、GIF、BMP 或 AVIF 图片": {"en":"Paste a PNG, JPEG, WebP, GIF, BMP, or AVIF image","es":"Pega una imagen PNG, JPEG, WebP, GIF, BMP o AVIF"},
  "剪贴板图片太大，请缩小后再粘贴": {"en":"The clipboard image is too large. Resize it and paste it again.","es":"La imagen del portapapeles es demasiado grande. Redimensiónala y vuelve a pegarla."},
  "无法读取剪贴板图片": {"en":"Could not read the clipboard image","es":"No se pudo leer la imagen del portapapeles"},
  "在终端打开 CMD": {"en":"Open CMD in Terminal","es":"Abrir CMD en Terminal"},
  "编辑器（选填）": {"en":"Editor (optional)","es":"Editor (opcional)"},
  "留空时打开项目文件夹": {"en":"Leave blank to open the project folder","es":"Déjalo vacío para abrir la carpeta del proyecto"},
  "Git 状态": {"en":"Git status","es":"Estado de Git"},
  "已暂存 {0}": {"en":"{0} staged","es":"{0} preparados"},
  "未暂存 {0}": {"en":"{0} unstaged","es":"{0} sin preparar"},
  "未跟踪 {0}": {"en":"{0} untracked","es":"{0} sin seguimiento"},
  "冲突 {0}": {"en":"{0} conflicts","es":"{0} conflictos"},
  "工作区干净": {"en":"Working tree clean","es":"Árbol de trabajo limpio"},
  "切换 Git 分支": {"en":"Switch Git branch","es":"Cambiar de rama de Git"},
  "切换分支": {"en":"Switch branch","es":"Cambiar de rama"},
  "切换分支（当前：{0}）": {"en":"Switch branch (current: {0})","es":"Cambiar de rama (actual: {0})"},
  "{0} · 当前分支：{1}": {"en":"{0} · Current branch: {1}","es":"{0} · Rama actual: {1}"},
  "分离 HEAD · {0}": {"en":"Detached HEAD · {0}","es":"HEAD separado · {0}"},
  "正在读取分支…": {"en":"Loading branches…","es":"Cargando ramas…"},
  "正在切换分支…": {"en":"Switching branch…","es":"Cambiando de rama…"},
  "目标分支": {"en":"Target branch","es":"Rama de destino"},
  "本地分支": {"en":"Local branches","es":"Ramas locales"},
  "远程跟踪分支": {"en":"Remote-tracking branches","es":"Ramas de seguimiento remoto"},
  "选择分支": {"en":"Choose a branch","es":"Elige una rama"},
  "搜索分支": {"en":"Search branches","es":"Buscar ramas"},
  "搜索分支，空格分隔关键词": {"en":"Search branches using space-separated terms","es":"Busca ramas con términos separados por espacios"},
  "没有匹配的分支": {"en":"No matching branches","es":"No hay ramas que coincidan"},
  "↑ ↓ 选择，回车切换": {"en":"↑ ↓ to select, Enter to switch","es":"↑ ↓ para elegir, Intro para cambiar"},
  "没有其他可切换的分支": {"en":"No other branches to switch to","es":"No hay otras ramas a las que cambiar"},
  "读取分支失败：{0}": {"en":"Could not load branches: {0}","es":"No se pudieron cargar las ramas: {0}"},
  "切换分支失败：{0}": {"en":"Could not switch branches: {0}","es":"No se pudo cambiar de rama: {0}"},
  "已切换分支": {"en":"Branch switched","es":"Rama cambiada"},
  "已切换到分支 {0}": {"en":"Switched to branch {0}","es":"Se cambió a la rama {0}"},
  "项目不存在或不属于当前电脑": {"en":"This project does not exist on the current computer","es":"Este proyecto no existe en el equipo actual"},
  "项目文件夹不存在，请检查项目路径": {"en":"The project folder is missing. Check the project path.","es":"No se encuentra la carpeta. Revisa la ruta del proyecto."},
  "当前系统不支持 CMD": {"en":"CMD is unavailable on this system","es":"CMD no está disponible en este sistema"},
  "请选择一个终端连接或项目": {"en":"Choose a terminal connection or project","es":"Elige una conexión de terminal o un proyecto"},
  "未找到 Git，请确认 Git 已安装并添加到 PATH": {"en":"Git was not found. Check that Git is installed and on PATH.","es":"No se encontró Git. Comprueba que esté instalado y en PATH."},
  "项目路径不在 Git 工作区中": {"en":"The project path is outside the Git worktree","es":"La ruta del proyecto está fuera del árbol de trabajo de Git"},
  "分支已不可用，请重新打开分支列表": {"en":"This branch is no longer available. Reopen the branch list.","es":"Esta rama ya no está disponible. Vuelve a abrir la lista de ramas."},
  "事项时间": {"en":"Item time","es":"Fecha y hora del asunto"},
  "事项时间：{0}": {"en":"Item time: {0}","es":"Fecha y hora del asunto: {0}"},
  "修改要求（选填）": {"en":"Editing request (optional)","es":"Instrucciones de edición (opcional)"},
  "例如：精简为行动项": {"en":"For example, turn this into action items","es":"Por ejemplo, convertirlo en acciones concretas"},
  "AI 优化": {"en":"Improve with AI","es":"Mejorar con IA"},
  "AI 建议": {"en":"AI suggestion","es":"Sugerencia de IA"},
  "保留原文": {"en":"Keep original","es":"Conservar el original"},
  "替换草稿": {"en":"Replace draft","es":"Reemplazar borrador"},
  "请先填写要优化的事项文字": {"en":"Enter item text to improve first","es":"Escribe primero el texto del asunto que quieres mejorar"},
  "AI 正在生成建议…": {"en":"AI is drafting a suggestion…","es":"La IA está preparando una sugerencia…"},
  "AI 未返回内容": {"en":"AI returned an empty response","es":"La IA devolvió una respuesta vacía"},
  "请把 AI 建议精简到 200 个字符以内": {"en":"Shorten the suggestion to 200 characters or fewer","es":"Acorta la sugerencia a un máximo de 200 caracteres"},
  "AI 生成失败：{0}": {"en":"AI generation failed: {0}","es":"Falló la generación con IA: {0}"},
  "请输入有效的事项时间": {"en":"Enter a valid date and time","es":"Introduce una fecha y hora válidas"},
  "拖动事项调整层级": {"en":"Drag to change item level","es":"Arrastra para cambiar el nivel del asunto"},
  "拖到另一条事项上设为子事项，向左拖动提升一级": { en: "Drop on another item to nest it, or drag left to move up a level", es: "Suelta sobre otro asunto para anidarlo o arrastra a la izquierda para subir un nivel" },
  "添加子事项": { en: "Add subtask", es: "Añadir subtarea" },
  "已添加子事项": { en: "Subtask added", es: "Subtarea añadida" },
  "为“{0}”添加子事项": { en: "Add a subtask to “{0}”", es: "Añadir una subtarea a «{0}»" },
  "提升一级": { en: "Move up one level", es: "Subir un nivel" },
  "上级事项：{0}": { en: "Parent item: {0}", es: "Asunto principal: {0}" },
  "拖到这里移至顶层": {"en":"Drop here to move to the top level","es":"Suelta aquí para mover al nivel superior"},
  "目标事项已不存在": {"en":"The target item no longer exists","es":"El asunto de destino ya no existe"},
  "不能移动到自身或自己的子事项下": {"en":"An item cannot become its own child or move under one of its subitems","es":"Un asunto no puede convertirse en su propio subasunto ni moverse debajo de uno de sus subasuntos"},
  "事项最多支持三级": {"en":"Items support up to three levels","es":"Los asuntos admiten hasta tres niveles"},
  "刷新状态": {"en":"Refresh status","es":"Actualizar estado"},
  "刷新 {0} 的状态": {"en":"Refresh status for {0}","es":"Actualizar estado de {0}"},
  "已刷新项目状态": {"en":"Project status refreshed","es":"Estado del proyecto actualizado"},
  "Git 管理": {"en":"Manage Git","es":"Gestionar Git"},
  "获取远程更新": {"en":"Fetch remote updates","es":"Obtener cambios remotos"},
  "拉取当前分支": {"en":"Pull current branch","es":"Actualizar rama actual"},
  "暂存全部改动": {"en":"Stage all changes","es":"Preparar todos los cambios"},
  "提交说明": {"en":"Commit message","es":"Mensaje del commit"},
  "AI 总结会将暂存区差异发送给主 AI，提交前可以编辑说明。": {"en":"Summarizing sends the staged diff to the main AI. You can edit the message before committing.","es":"El resumen envía las diferencias preparadas a la IA principal. Puedes editar el mensaje antes de hacer el commit."},
  "AI 总结暂存改动": {"en":"Summarize staged changes with AI","es":"Resumir cambios preparados con IA"},
  "提交暂存改动": {"en":"Commit staged changes","es":"Hacer commit de los cambios preparados"},
  "Git 操作失败：{0}": {"en":"Git operation failed: {0}","es":"Falló la operación de Git: {0}"},
  "上游 {0} · 领先 {1} · 落后 {2}": {"en":"Upstream {0} · {1} ahead · {2} behind","es":"Rama de seguimiento {0} · {1} por delante · {2} por detrás"},
  "当前分支没有配置上游分支": {"en":"The current branch has no upstream configured","es":"La rama actual no tiene configurada una rama de seguimiento"},
  "{0} 项改动 · {1} 项已暂存": {"en":"{0} changes · {1} staged","es":"{0} cambios · {1} preparados"},
  "已暂存": {"en":"Staged","es":"Preparado"},
  "已暂存且有新改动": {"en":"Staged with further edits","es":"Preparado con cambios adicionales"},
  "未暂存": {"en":"Unstaged","es":"Sin preparar"},
  "有冲突": {"en":"Conflicted","es":"Con conflictos"},
  "还剩 {0} 项改动": {"en":"{0} more changes","es":"{0} cambios más"},
  "暂存改动已变化，请重新生成或编辑提交说明": {"en":"Staged changes have changed. Regenerate or edit the commit message.","es":"Los cambios preparados han variado. Vuelve a generar o edita el mensaje del commit."},
  "正在读取项目状态…": {"en":"Reading project status…","es":"Consultando el estado del proyecto…"},
  "AI 正在总结暂存改动…": {"en":"AI is summarizing staged changes…","es":"La IA está resumiendo los cambios preparados…"},
  "差异较长，AI 仅总结了前一部分，请检查提交说明": {"en":"The diff was long, so AI summarized the first part. Review the commit message.","es":"Las diferencias eran extensas y la IA resumió la primera parte. Revisa el mensaje del commit."},
  "提交说明已生成，请检查后提交": {"en":"Review the generated message before committing","es":"Revisa el mensaje generado antes de hacer el commit"},
  "正在提交改动…": {"en":"Committing changes…","es":"Creando el commit…"},
  "暂存改动已提交": {"en":"Staged changes committed","es":"Se creó el commit con los cambios preparados"},
  "正在获取远程更新…": {"en":"Fetching remote updates…","es":"Obteniendo cambios remotos…"},
  "正在拉取当前分支…": {"en":"Pulling current branch…","es":"Actualizando la rama actual…"},
  "正在暂存改动…": {"en":"Staging changes…","es":"Preparando cambios…"},
  "已获取远程更新": {"en":"Remote updates fetched","es":"Cambios remotos obtenidos"},
  "当前分支已更新": {"en":"Current branch updated","es":"Rama actual actualizada"},
  "改动已暂存": {"en":"Changes staged","es":"Cambios preparados"},
  "无法读取 Git 分支比较结果": {"en":"Could not read the Git branch comparison","es":"No se pudo leer la comparación de ramas de Git"},
  "请先切换到要拉取的本地分支": {"en":"Switch to the local branch you want to pull first","es":"Cambia primero a la rama local que quieras actualizar"},
  "当前分支已变更，请刷新后重试": {"en":"The current branch changed. Refresh and try again.","es":"Cambió la rama actual. Actualiza el estado e inténtalo de nuevo."},
  "暂存区或当前分支已变更，请刷新后重试": {"en":"The index or current branch changed. Refresh and try again.","es":"Cambió el área de preparación o la rama actual. Actualiza el estado e inténtalo de nuevo."},
  "请先暂存要提交的改动": {"en":"Stage the changes to commit first","es":"Prepara primero los cambios para el commit"},
  "提交说明需要在 1～4000 个字符之间": {"en":"Enter a commit message of 1 to 4000 characters","es":"Introduce un mensaje de commit de entre 1 y 4000 caracteres"},
};
