import React, { createContext, useContext } from "react";

export type UiLocale = "es" | "en";

export const MESSAGES = {
  es: {
    appTitle: "BranFlow · Notas locales para tus llamadas",

    // Sidebar
    newNote: "Nueva",
    newNoteShortcut: "Nueva nota (⌘N)",
    closeSidebar: "Cerrar barra lateral",
    audioDetected: "Audio detectado en tu equipo",
    record: "Grabar",
    searchPlaceholder: "Buscar notas o transcripciones...",
    clearSearch: "Limpiar búsqueda",
    filterByFolder: "Filtrar por carpeta",
    allFolders: "Todas las carpetas",
    emptySearch: "Sin coincidencias en notas ni transcripciones.",
    emptyMeetings: "Crea tu primera nota para grabar una llamada.",
    untitled: "Sin título",
    recordingNow: "Grabando ahora",
    voicesCount: (n: number) => `${n} voces`,
    localReady: "Local listo",
    missingWhisper: "Falta Whisper",
    settingsTooltip: "Configurar idioma, audio y Whisper local",
    switchToLight: "Cambiar a modo claro",
    switchToDark: "Cambiar a modo oscuro",
    toggleTheme: "Cambiar tema",
    settings: "Ajustes",
    groupToday: "Hoy",
    groupYesterday: "Ayer",
    groupThisWeek: "Esta semana",
    groupEarlier: "Anteriores",

    // Workspace
    emptyHeadline: "Tus llamadas, siempre en tu equipo",
    emptyBody:
      "Captura el audio de Google Meet, Zoom o Teams desde tu equipo, diferencia automáticamente a cada hablante y guarda tus notas de forma privada.",
    createFirstNote: "Crear primera nota",
    openMeetingsList: "Abrir lista de llamadas",
    notesViewAria: "Vista de notas",
    tabRaw: "Mis notas",
    tabEnhanced: "Mejoradas",
    tabSplit: "Dividida",
    saving: "Guardando...",
    saved: "Guardado",
    copyMarkdownTitle: "Copiar nota en Markdown",
    copy: "Copiar",
    copied: "Copiado",
    exportMarkdownTitle: "Exportar a archivo Markdown (.md)",
    deleteMeetingTitle: "Eliminar llamada",
    toggleTranscriptAria: "Alternar panel de transcripción",
    toggleTranscriptTitle: "Transcripción y participantes (⌘\\)",
    transcriptCount: (n: number) => `Transcripción (${n})`,
    titlePlaceholder: "Título de la llamada...",
    platformAria: "Plataforma de la llamada",
    folderAria: "Carpeta",
    folderPlaceholder: "Carpeta",
    recordingLangTitle: "Idioma de transcripción para esta grabación",
    recordingLangAria: "Idioma de esta grabación",
    defaultLangBadge: (short: string) => `${short} (Predet.)`,
    openSettings: "Abrir ajustes",
    rawNotesPlaceholder:
      "Escribe apuntes breves durante tu llamada... Al terminar, pulsa «Mejorar notas» para combinarlos con la transcripción atribuida por hablante.",
    noEnhancedTitle: "Aún no has generado notas mejoradas para esta llamada",
    noEnhancedBody:
      "BranFlow toma tus apuntes manuales como guía y los completa con acuerdos, contexto y tareas atribuidas a cada persona desde la transcripción local.",
    generateEnhanced: "Generar notas mejoradas",
    synthesisSummary: (n: number) =>
      `Síntesis basada en tus notas y ${n} ${n === 1 ? "intervención" : "intervenciones"}`,
    viewFormatted: "Ver formateado",
    editMarkdown: "Editar Markdown",
    splitRawHeading: "Mis apuntes en vivo",
    splitRawPlaceholder: "Tus apuntes rápidos durante la reunión...",
    splitEnhancedHeading: "Notas mejoradas",
    splitEnhancedEmpty:
      "Pulsa «Mejorar notas» en la barra inferior para sintetizar tus apuntes con la transcripción.",
    recordCall: "Grabar llamada",
    stopRecording: "Detener grabación",
    pause: "Pausar",
    resume: "Reanudar",
    audioLevelsTitle:
      "Niveles de entrada: Micrófono (Tú) y Audio del sistema (Llamada)",
    templateAria: "Plantilla de notas",
    enhanceNotes: "Mejorar notas",
    enhancing: "Mejorando...",
    markPending: "Marcar pendiente",
    markDone: "Marcar completada",

    // Transcript drawer
    drawerAria: "Panel de llamada",
    drawerTranscript: "Transcripción",
    drawerActions: (n: number) => (n > 0 ? `Acciones (${n})` : "Acciones"),
    drawerSpeakers: (n: number) => `Voces (${n})`,
    drawerAsk: "Preguntar",
    addActionTitle: "Crear action item desde esta frase",
    addActionShort: "Acción",
    extractActions: "Extraer de transcripción",
    extractingActions: "Extrayendo...",
    newManualAction: "Manual",
    actionsEmptyTitle: "Sin action items todavía",
    actionsEmptyBody:
      "Extrae tareas automáticamente desde la transcripción, haz clic en «Acción» sobre cualquier frase o crea una manualmente para revisarla y enviarla como ticket.",
    actionTitlePlaceholder: "Título del action item...",
    actionDescriptionPlaceholder: "Contexto y detalles del ticket (Markdown)...",
    actionUnassigned: "Sin asignar",
    actionPriorityUrgent: "Urgente",
    actionPriorityHigh: "Alta",
    actionPriorityMedium: "Media",
    actionPriorityLow: "Baja",
    actionShowDetails: "Detalles",
    actionHideDetails: "Ocultar",
    actionApproveAria: "Aprobar para crear ticket",
    actionCreateTicket: "Crear ticket",
    actionDeleteAria: "Eliminar action item",
    actionStatusPending: "Por revisar",
    actionStatusApproved: "Aprobada",
    actionStatusCreated: "Ticket creado",
    actionBatchSelected: (n: number) =>
      `${n} ${n === 1 ? "aprobada" : "aprobadas"}`,
    actionBatchCreate: (n: number) =>
      `Crear ${n} ${n === 1 ? "ticket" : "tickets"}`,
    actionLabelsPlaceholder: "Etiquetas separadas por coma (ej. producto, bug)",
    actionSourceQuoteLabel: "Cita de la transcripción",

    // Ticket creation modal
    ticketModalTitleSingle: "Revisar y crear ticket",
    ticketModalTitleBatch: (n: number) => `Crear ${n} tickets`,
    ticketProviderLabel: "Proveedor",
    ticketDestinationLabel: "Destino",
    ticketLoadingTargets: "Cargando destinos...",
    ticketRefreshTargets: "Actualizar lista",
    ticketManualTargetPlaceholder: "o escribe manualmente (ej. owner/repo)",
    ticketTitleLabel: "Título del ticket",
    ticketPriorityLabel: "Prioridad",
    ticketLabelsLabel: "Etiquetas (separadas por coma)",
    ticketDescriptionLabel: "Descripción (Markdown)",
    ticketProviderNotConfigured:
      "Este proveedor aún no tiene credenciales configuradas.",
    ticketConfigureNow: "Configurar en Ajustes",
    ticketCreateConfirm: "Crear ticket",
    ticketCreateBatchConfirm: (n: number) => `Crear ${n} tickets`,
    ticketCreating: "Creando ticket...",
    ticketCreatingBatch: (done: number, total: number) =>
      `Creando ${done} de ${total}...`,
    ticketItemsToCreate: "Action items incluidos en este lote",

    // Integrations settings
    settingsTabIntegrations: "Integraciones",
    integrationsIntro:
      "Conecta tus gestores de tickets para publicar action items revisados directamente desde cada llamada.",
    integrationsTestConnection: "Probar conexión",
    integrationsTesting: "Probando...",
    integrationsConnectedAs: (name: string, detail: string) =>
      detail ? `Conectado como ${name} (${detail})` : `Conectado como ${name}`,
    integrationsDefaultTarget: "Destino predeterminado",
    integrationsSelectTarget: "Seleccionar destino...",
    integrationsDefaultLabels: "Etiquetas predeterminadas (opcional)",
    integrationsDefaultLabelsPlaceholder: "branflow, meeting",
    integrationsEnabledLabel: "Habilitado",
    integrationsFutureNote:
      "Arquitectura lista para añadir nuevos proveedores (Jira, Notion, Asana, etc.) sin cambios en el flujo de revisión.",
    toastExtractedActions: (added: number) =>
      added > 0
        ? `Se extrajeron ${added} action items para revisión.`
        : "No se encontraron nuevos action items en la transcripción.",
    toastActionAdded: "Action item creado para revisión.",
    toastTicketCreated: (id: string) => `Ticket ${id} creado correctamente.`,
    toastBatchCreated: (count: number) =>
      `Se crearon ${count} tickets correctamente.`,
    toastIntegrationSaved: "Integración guardada.",
    closePanel: "Cerrar panel",
    filterDialoguePlaceholder: "Filtrar diálogo...",
    filterSpeakerAria: "Filtrar por hablante",
    allSpeakers: "Todos",
    importAudioTitle:
      "Importar y transcribir archivo de audio (.wav, .mp3, .m4a)",
    waitingAudioTitle: "Esperando audio de la llamada",
    noMatchingSegmentsTitle: "Sin fragmentos que coincidan",
    waitingAudioBody:
      "Pulsa «Grabar llamada» para capturar tu micrófono y el audio del equipo, o importa una grabación.",
    noMatchingSegmentsBody:
      "Prueba con otra palabra o quita el filtro de hablante.",
    changeSpeakerTitle: "Cambiar o renombrar hablante",
    sourceMicTitle: "Capturado desde tu micrófono",
    sourceSystemTitle: "Capturado desde audio del sistema",
    citeTitle: "Insertar cita en tus notas",
    cite: "Citar",
    assignTurnTo: "Asignar este turno a:",
    save: "Guardar",
    cancel: "Cancelar",
    doubleClickToEdit: "Doble clic para corregir texto",
    speakersIntro:
      "Tu micrófono se asigna a tu perfil local; las voces del sistema se agrupan automáticamente por timbre y tono. Puedes renombrarlas o fusionarlas en cualquier momento.",
    saveNameAria: "Guardar nombre",
    localMicrophone: "Micrófono local",
    systemAudio: "Audio del sistema",
    mergeWith: "Fusionar con...",
    mergeAria: (name: string) => `Fusionar ${name} con otro hablante`,
    askHeading: "Consulta tus notas y transcripción",
    askIntro:
      "Haz preguntas sobre acuerdos, tareas o intervenciones de cualquier participante de esta llamada. Todo se procesa localmente.",
    suggestedQuestions: [
      "¿Cuáles son las tareas pendientes y responsables?",
      "¿Qué decisiones se tomaron en la llamada?",
      "Resume lo que dijo cada participante",
    ],
    analyzingTranscript: "Analizando transcripción...",
    askPlaceholder: "Pregunta sobre esta llamada...",
    sendQuestionAria: "Enviar pregunta",
    askErrorPrefix: "No se pudo responder:",

    // Settings modal
    settingsTitle: "Ajustes",
    closeSettingsAria: "Cerrar ajustes",
    settingsTabGeneral: "General",
    settingsTabAudio: "Audio y voces",
    settingsTabWhisper: "Whisper local",
    settingsTabAi: "Mejora de notas",
    uiLanguageLabel: "Idioma de la interfaz",
    uiLanguageHelp: "Cambia el idioma de botones, menús y resúmenes locales.",
    appearanceLabel: "Apariencia",
    themeLight: "Claro",
    themeDark: "Oscuro",
    userNameLabel: "Tu nombre en transcripciones",
    userNamePlaceholder: "Tú",
    captureSystemTitle: "Capturar audio del sistema",
    captureSystemBody:
      "Escucha Google Meet, Zoom, Teams o Slack directamente desde tu equipo.",
    captureMicTitle: "Capturar micrófono local",
    captureMicBody:
      "Aísla tu propia voz en un canal independiente para distinguirte con precisión de los participantes remotos.",
    micDeviceLabel: "Micrófono de entrada",
    systemDefaultDevice: "Predeterminado del sistema",
    defaultSuffix: "(Predeterminado)",
    diarizationSensitivityLabel:
      "Sensibilidad para separar hablantes remotos",
    diarizationGroupMore: "Agrupa más voces juntas",
    diarizationSplitMore: "Crea más hablantes distintos",
    saveWavTitle: "Guardar archivo WAV local además de la transcripción",
    saveWavBody:
      "Desactivado por defecto para ahorrar espacio y conservar solo el texto en tu equipo.",
    micDeniedWarning:
      "Permiso de micrófono denegado. Actívalo en Ajustes del Sistema > Privacidad y seguridad > Micrófono.",
    defaultTranscriptionLangLabel: "Idioma predeterminado de transcripción",
    defaultTranscriptionLangHelp:
      "Puedes cambiar el idioma de forma individual en cualquier grabación.",
    whisperModelsLabel:
      "Modelos Whisper acelerados por Metal (100% offline)",
    modelReady: "Listo",
    download: "Descargar",
    aiEngineLabel: "Motor para «Mejorar notas» y «Preguntar»",
    aiLocalBuiltin: "Local integrado",
    aiOllama: "Ollama (local)",
    aiOpenaiCompatible: "API compatible",
    aiLocalBuiltinDesc:
      "Funciona inmediatamente sin instalar servidores extra: organiza tus notas y extrae decisiones, tareas y citas atribuidas a cada hablante.",
    aiExternalDesc:
      "Conecta un modelo local como Ollama (http://localhost:11434/v1) o LM Studio para redacción generativa 100% privada.",
    baseUrlLabel: "URL base (compatible con /chat/completions)",
    modelLabel: "Modelo",
    apiKeyLabel: "Clave API (opcional para servidores locales)",
    saveChanges: "Guardar cambios",

    // Toasts & runtime notices
    toastLoadError: (e: string) => `No se pudo cargar la nota: ${e}`,
    toastStartError: (e: string) => `Error al iniciar: ${e}`,
    toastModelReady: "Modelo Whisper local descargado y listo.",
    toastCreateError: (e: string) => `No se pudo crear la nota: ${e}`,
    toastSaveError: (e: string) => `Error al guardar: ${e}`,
    toastDeleteError: (e: string) => `No se pudo eliminar: ${e}`,
    toastImportDone: (segs: number, spks: number) =>
      `Audio transcrito: ${segs} intervenciones y ${spks} voces detectadas.`,
    toastCited: (name: string) => `Cita de ${name} agregada a tus notas.`,
    toastModelError: (e: string) => `Error descargando modelo: ${e}`,
    detectedCallTitle: (app: string, time: string) =>
      `Llamada en ${app} (${time})`,
    newMeetingDefaultTitle: "Nueva llamada",
    otherCall: "Otra llamada",
    callFallback: "Llamada",
    exportFallbackName: "llamada",

    // Localized built-in catalog items
    templates: {
      executive_summary: "Resumen ejecutivo",
      one_on_one: "Reunión 1:1",
      discovery_sales: "Descubrimiento y ventas",
      daily_standup: "Daily / Standup",
      product_tech: "Diseño técnico y producto",
    } as Record<string, string>,
    models: {
      tiny: {
        name: "Whisper Tiny",
        description:
          "Ultra ligero y rápido. Ideal para pruebas rápidas o equipos con poca memoria.",
      },
      base: {
        name: "Whisper Base (Recomendado)",
        description:
          "Equilibrio óptimo entre velocidad en tiempo real y precisión en español e inglés.",
      },
      small: {
        name: "Whisper Small",
        description:
          "Alta precisión multilingüe con excelente manejo de terminología técnica.",
      },
      "large-v3-turbo-q5": {
        name: "Whisper Large v3 Turbo (Q5)",
        description:
          "Máxima calidad en Apple Silicon (Metal) con gran velocidad y precisión.",
      },
    } as Record<string, { name: string; description: string }>,
    languages: [
      { id: "es", label: "Español", shortLabel: "Español" },
      { id: "en", label: "Inglés", shortLabel: "Inglés" },
      {
        id: "auto",
        label: "Detección automática (Español / Inglés)",
        shortLabel: "Auto",
      },
      { id: "pt", label: "Portugués", shortLabel: "Portugués" },
      { id: "fr", label: "Francés", shortLabel: "Francés" },
      { id: "de", label: "Alemán", shortLabel: "Alemán" },
      { id: "it", label: "Italiano", shortLabel: "Italiano" },
    ],
  },

  en: {
    appTitle: "BranFlow · Local notes for your calls",

    // Sidebar
    newNote: "New",
    newNoteShortcut: "New note (⌘N)",
    closeSidebar: "Close sidebar",
    audioDetected: "Audio detected on your Mac",
    record: "Record",
    searchPlaceholder: "Search notes or transcripts...",
    clearSearch: "Clear search",
    filterByFolder: "Filter by folder",
    allFolders: "All folders",
    emptySearch: "No matches in notes or transcripts.",
    emptyMeetings: "Create your first note to record a call.",
    untitled: "Untitled",
    recordingNow: "Recording now",
    voicesCount: (n: number) => `${n} ${n === 1 ? "speaker" : "speakers"}`,
    localReady: "Local ready",
    missingWhisper: "Whisper needed",
    settingsTooltip: "Configure language, audio, and local Whisper",
    switchToLight: "Switch to light mode",
    switchToDark: "Switch to dark mode",
    toggleTheme: "Toggle theme",
    settings: "Settings",
    groupToday: "Today",
    groupYesterday: "Yesterday",
    groupThisWeek: "This week",
    groupEarlier: "Earlier",

    // Workspace
    emptyHeadline: "Your calls, always on your Mac",
    emptyBody:
      "Capture audio from Google Meet, Zoom, or Teams right from your device, automatically distinguish each speaker, and keep your notes private.",
    createFirstNote: "Create first note",
    openMeetingsList: "Open calls list",
    notesViewAria: "Notes view",
    tabRaw: "My notes",
    tabEnhanced: "Enhanced",
    tabSplit: "Split",
    saving: "Saving...",
    saved: "Saved",
    copyMarkdownTitle: "Copy note as Markdown",
    copy: "Copy",
    copied: "Copied",
    exportMarkdownTitle: "Export to Markdown file (.md)",
    deleteMeetingTitle: "Delete call",
    toggleTranscriptAria: "Toggle transcript panel",
    toggleTranscriptTitle: "Transcript and speakers (⌘\\)",
    transcriptCount: (n: number) => `Transcript (${n})`,
    titlePlaceholder: "Call title...",
    platformAria: "Call platform",
    folderAria: "Folder",
    folderPlaceholder: "Folder",
    recordingLangTitle: "Transcription language for this recording",
    recordingLangAria: "Language for this recording",
    defaultLangBadge: (short: string) => `${short} (Default)`,
    openSettings: "Open settings",
    rawNotesPlaceholder:
      "Jot down rough notes during your call... When done, click «Enhance notes» to blend them with the speaker-attributed transcript.",
    noEnhancedTitle: "No enhanced notes generated for this call yet",
    noEnhancedBody:
      "BranFlow uses your handwritten notes as the backbone and fills in decisions, context, and action items attributed to each speaker from the local transcript.",
    generateEnhanced: "Generate enhanced notes",
    synthesisSummary: (n: number) =>
      `Synthesized from your notes and ${n} ${n === 1 ? "turn" : "turns"}`,
    viewFormatted: "View formatted",
    editMarkdown: "Edit Markdown",
    splitRawHeading: "My live notes",
    splitRawPlaceholder: "Your quick notes during the meeting...",
    splitEnhancedHeading: "Enhanced notes",
    splitEnhancedEmpty:
      "Click «Enhance notes» in the bottom bar to combine your notes with the transcript.",
    recordCall: "Record call",
    stopRecording: "Stop recording",
    pause: "Pause",
    resume: "Resume",
    audioLevelsTitle: "Input levels: Microphone (You) and System Audio (Call)",
    templateAria: "Notes template",
    enhanceNotes: "Enhance notes",
    enhancing: "Enhancing...",
    markPending: "Mark incomplete",
    markDone: "Mark complete",

    // Transcript drawer
    drawerAria: "Call panel",
    drawerTranscript: "Transcript",
    drawerActions: (n: number) => (n > 0 ? `Actions (${n})` : "Actions"),
    drawerSpeakers: (n: number) => `Speakers (${n})`,
    drawerAsk: "Ask",
    addActionTitle: "Create action item from this line",
    addActionShort: "Action",
    extractActions: "Extract from transcript",
    extractingActions: "Extracting...",
    newManualAction: "Manual",
    actionsEmptyTitle: "No action items yet",
    actionsEmptyBody:
      "Extract tasks automatically from the transcript, click «Action» on any spoken turn, or add one manually to review and publish as a ticket.",
    actionTitlePlaceholder: "Action item title...",
    actionDescriptionPlaceholder: "Ticket context and details (Markdown)...",
    actionUnassigned: "Unassigned",
    actionPriorityUrgent: "Urgent",
    actionPriorityHigh: "High",
    actionPriorityMedium: "Medium",
    actionPriorityLow: "Low",
    actionShowDetails: "Details",
    actionHideDetails: "Hide",
    actionApproveAria: "Approve for ticket creation",
    actionCreateTicket: "Create ticket",
    actionDeleteAria: "Delete action item",
    actionStatusPending: "To review",
    actionStatusApproved: "Approved",
    actionStatusCreated: "Ticket created",
    actionBatchSelected: (n: number) => `${n} approved`,
    actionBatchCreate: (n: number) =>
      `Create ${n} ${n === 1 ? "ticket" : "tickets"}`,
    actionLabelsPlaceholder: "Comma-separated labels (e.g. product, bug)",
    actionSourceQuoteLabel: "Transcript quote",

    // Ticket creation modal
    ticketModalTitleSingle: "Review & create ticket",
    ticketModalTitleBatch: (n: number) => `Create ${n} tickets`,
    ticketProviderLabel: "Provider",
    ticketDestinationLabel: "Destination",
    ticketLoadingTargets: "Loading destinations...",
    ticketRefreshTargets: "Refresh list",
    ticketManualTargetPlaceholder: "or type manually (e.g. owner/repo)",
    ticketTitleLabel: "Ticket title",
    ticketPriorityLabel: "Priority",
    ticketLabelsLabel: "Labels (comma-separated)",
    ticketDescriptionLabel: "Description (Markdown)",
    ticketProviderNotConfigured:
      "This provider does not have credentials configured yet.",
    ticketConfigureNow: "Configure in Settings",
    ticketCreateConfirm: "Create ticket",
    ticketCreateBatchConfirm: (n: number) => `Create ${n} tickets`,
    ticketCreating: "Creating ticket...",
    ticketCreatingBatch: (done: number, total: number) =>
      `Creating ${done} of ${total}...`,
    ticketItemsToCreate: "Action items in this batch",

    // Integrations settings
    settingsTabIntegrations: "Integrations",
    integrationsIntro:
      "Connect your issue trackers to publish reviewed action items directly from any call.",
    integrationsTestConnection: "Test connection",
    integrationsTesting: "Testing...",
    integrationsConnectedAs: (name: string, detail: string) =>
      detail ? `Connected as ${name} (${detail})` : `Connected as ${name}`,
    integrationsDefaultTarget: "Default destination",
    integrationsSelectTarget: "Select destination...",
    integrationsDefaultLabels: "Default labels (optional)",
    integrationsDefaultLabelsPlaceholder: "branflow, meeting",
    integrationsEnabledLabel: "Enabled",
    integrationsFutureNote:
      "Extensible provider architecture ready for future trackers (Jira, Notion, Asana, etc.) without changing the review flow.",
    toastExtractedActions: (added: number) =>
      added > 0
        ? `Extracted ${added} action items for review.`
        : "No new action items found in the transcript.",
    toastActionAdded: "Action item added for review.",
    toastTicketCreated: (id: string) => `Ticket ${id} created successfully.`,
    toastBatchCreated: (count: number) =>
      `Created ${count} tickets successfully.`,
    toastIntegrationSaved: "Integration saved.",
    closePanel: "Close panel",
    filterDialoguePlaceholder: "Filter transcript...",
    filterSpeakerAria: "Filter by speaker",
    allSpeakers: "All",
    importAudioTitle: "Import and transcribe audio file (.wav, .mp3, .m4a)",
    waitingAudioTitle: "Waiting for call audio",
    noMatchingSegmentsTitle: "No matching segments",
    waitingAudioBody:
      "Click «Record call» to capture your microphone and system audio, or import an existing recording.",
    noMatchingSegmentsBody: "Try another keyword or clear the speaker filter.",
    changeSpeakerTitle: "Reassign or rename speaker",
    sourceMicTitle: "Captured from your microphone",
    sourceSystemTitle: "Captured from system audio",
    citeTitle: "Insert quote into your notes",
    cite: "Cite",
    assignTurnTo: "Assign this turn to:",
    save: "Save",
    cancel: "Cancel",
    doubleClickToEdit: "Double-click to edit text",
    speakersIntro:
      "Your microphone is assigned to your local profile; remote voices are automatically clustered by timbre and pitch. Rename or merge them anytime.",
    saveNameAria: "Save name",
    localMicrophone: "Local microphone",
    systemAudio: "System audio",
    mergeWith: "Merge with...",
    mergeAria: (name: string) => `Merge ${name} with another speaker`,
    askHeading: "Ask your notes & transcript",
    askIntro:
      "Ask about decisions, action items, or what any speaker said during this call. Everything runs locally.",
    suggestedQuestions: [
      "What are the pending action items and owners?",
      "What decisions were made in this call?",
      "Summarize what each participant said",
    ],
    analyzingTranscript: "Analyzing transcript...",
    askPlaceholder: "Ask about this call...",
    sendQuestionAria: "Send question",
    askErrorPrefix: "Could not answer:",

    // Settings modal
    settingsTitle: "Settings",
    closeSettingsAria: "Close settings",
    settingsTabGeneral: "General",
    settingsTabAudio: "Audio & voices",
    settingsTabWhisper: "Local Whisper",
    settingsTabAi: "Note enhancement",
    uiLanguageLabel: "Interface language",
    uiLanguageHelp: "Changes the language of menus, buttons, and local summaries.",
    appearanceLabel: "Appearance",
    themeLight: "Light",
    themeDark: "Dark",
    userNameLabel: "Your name in transcripts",
    userNamePlaceholder: "You",
    captureSystemTitle: "Capture system audio",
    captureSystemBody:
      "Listen to Google Meet, Zoom, Teams, or Slack directly from your Mac.",
    captureMicTitle: "Capture local microphone",
    captureMicBody:
      "Isolates your own voice on an independent channel to cleanly separate you from remote participants.",
    micDeviceLabel: "Input microphone",
    systemDefaultDevice: "System default",
    defaultSuffix: "(Default)",
    diarizationSensitivityLabel: "Remote speaker separation sensitivity",
    diarizationGroupMore: "Group more voices together",
    diarizationSplitMore: "Detect more distinct speakers",
    saveWavTitle: "Save local WAV recording alongside transcript",
    saveWavBody:
      "Disabled by default to save disk space and keep only text on your device.",
    micDeniedWarning:
      "Microphone permission denied. Enable it in System Settings > Privacy & Security > Microphone.",
    defaultTranscriptionLangLabel: "Default transcription language",
    defaultTranscriptionLangHelp:
      "You can override the language individually for any recording.",
    whisperModelsLabel: "Metal-accelerated Whisper models (100% offline)",
    modelReady: "Ready",
    download: "Download",
    aiEngineLabel: "Engine for «Enhance notes» and «Ask»",
    aiLocalBuiltin: "Built-in local",
    aiOllama: "Ollama (local)",
    aiOpenaiCompatible: "Compatible API",
    aiLocalBuiltinDesc:
      "Works right away with no extra servers: organizes your notes and extracts decisions, action items, and speaker-attributed quotes.",
    aiExternalDesc:
      "Connect a local server such as Ollama (http://localhost:11434/v1) or LM Studio for private generative note enhancement.",
    baseUrlLabel: "Base URL (/chat/completions compatible)",
    modelLabel: "Model",
    apiKeyLabel: "API key (optional for local servers)",
    saveChanges: "Save changes",

    // Toasts & runtime notices
    toastLoadError: (e: string) => `Could not load note: ${e}`,
    toastStartError: (e: string) => `Startup error: ${e}`,
    toastModelReady: "Local Whisper model downloaded and ready.",
    toastCreateError: (e: string) => `Could not create note: ${e}`,
    toastSaveError: (e: string) => `Save error: ${e}`,
    toastDeleteError: (e: string) => `Could not delete: ${e}`,
    toastImportDone: (segs: number, spks: number) =>
      `Audio transcribed: ${segs} turns and ${spks} speakers detected.`,
    toastCited: (name: string) => `Added quote from ${name} to your notes.`,
    toastModelError: (e: string) => `Model download failed: ${e}`,
    detectedCallTitle: (app: string, time: string) => `${app} call (${time})`,
    newMeetingDefaultTitle: "New call",
    otherCall: "Other call",
    callFallback: "Call",
    exportFallbackName: "call",

    // Localized built-in catalog items
    templates: {
      executive_summary: "Executive summary",
      one_on_one: "1:1 meeting",
      discovery_sales: "Discovery & sales",
      daily_standup: "Daily / Standup",
      product_tech: "Tech & product design",
    } as Record<string, string>,
    models: {
      tiny: {
        name: "Whisper Tiny",
        description:
          "Ultra-light and fast. Great for quick tests or low-memory setups.",
      },
      base: {
        name: "Whisper Base (Recommended)",
        description:
          "Best balance between real-time speed and multilingual accuracy.",
      },
      small: {
        name: "Whisper Small",
        description:
          "High multilingual accuracy with strong technical vocabulary handling.",
      },
      "large-v3-turbo-q5": {
        name: "Whisper Large v3 Turbo (Q5)",
        description:
          "Top quality on Apple Silicon (Metal) with fast real-time inference.",
      },
    } as Record<string, { name: string; description: string }>,
    languages: [
      { id: "es", label: "Spanish", shortLabel: "Spanish" },
      { id: "en", label: "English", shortLabel: "English" },
      {
        id: "auto",
        label: "Auto-detect (Spanish / English)",
        shortLabel: "Auto",
      },
      { id: "pt", label: "Portuguese", shortLabel: "Portuguese" },
      { id: "fr", label: "French", shortLabel: "French" },
      { id: "de", label: "German", shortLabel: "German" },
      { id: "it", label: "Italian", shortLabel: "Italian" },
    ],
  },
} as const;

export type Messages = (typeof MESSAGES)["es"] | (typeof MESSAGES)["en"];

interface I18nContextValue {
  locale: UiLocale;
  t: Messages;
}

const I18nContext = createContext<I18nContextValue>({
  locale: "es",
  t: MESSAGES.es,
});

export const I18nProvider: React.FC<{
  locale: UiLocale;
  children: React.ReactNode;
}> = ({ locale, children }) => {
  const safeLocale: UiLocale = locale === "en" ? "en" : "es";
  return (
    <I18nContext.Provider value={{ locale: safeLocale, t: MESSAGES[safeLocale] }}>
      {children}
    </I18nContext.Provider>
  );
};

export function useI18n() {
  return useContext(I18nContext);
}

export function normalizeLocale(value?: string | null): UiLocale {
  return value === "en" ? "en" : "es";
}
