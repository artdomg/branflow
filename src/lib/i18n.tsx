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
    tabActions: (n: number) => (n > 0 ? `Action Items (${n})` : "Action Items"),
    tabSplit: "Dividida",
    extractActionsDock: "Extraer acciones",
    postRecordingPrompt:
      "Grabación finalizada. Elige cómo continuar con tu llamada:",
    postRecordingTitle: "Grabación finalizada",
    postRecordingMeta: (n: number) =>
      `${n} ${n === 1 ? "intervención lista" : "intervenciones listas"}`,
    postRecCleanTranscript: "Limpiar transcripción",
    postRecCleanedDone: "Transcripción limpia",
    postRecEnhanceNotes: "Mejorar notas",
    postRecEnhancedDone: "Notas mejoradas",
    postRecExtractActions: "Extraer acciones",
    postRecExtractedDone: (n: number) => `${n} acciones`,
    dismissBanner: "Ocultar",
    actionsFilterAll: "Todas",
    actionsFilterPending: "Por revisar",
    actionsFilterApproved: "Aprobadas",
    actionsFilterCreated: "Tickets",
    actionSplit: "Separar",
    actionSplitTitle: "Dividir este action item en dos tickets independientes",
    actionMergeSelected: (n: number) => `Fusionar (${n})`,
    actionMergeTitle: "Combinar los action items seleccionados en un solo ticket",
    actionJumpToQuote: "Ver en transcripción",
    actionEngineLabel: "Motor de análisis",
    actionLangLabel: "Idioma de los action items",
    actionLangTranscript: "Idioma: Transcripción",
    actionContextLabel: "Contexto para filtrar action items",
    actionContextPlaceholder:
      "Enfoque opcional: ej. Solo tareas técnicas o asignadas a mí; ignora diseño o logística…",
    actionContextDefaultHint: "Usando contexto predeterminado de Ajustes (puedes afinarlo aquí)",
    actionContextClear: "Limpiar contexto",
    settingsActionContextTitle: "Contexto predeterminado para extraer action items",
    settingsActionContextHelp:
      "Indica tu rol, equipo o qué tipo de tareas son relevantes para ti. Se aplicará automáticamente al extraer action items para evitar tareas irrelevantes o fuera de tu alcance.",
    settingsActionContextPlaceholder:
      "Ej.: Soy Lead Backend del equipo de plataforma. Extrae solo tareas técnicas, bugs o compromisos asignados a mí o a backend; ignora temas de diseño, marketing o comentarios informativos.",
    aiClaudeCli: "Claude Code",
    aiCodexCli: "Codex CLI",
    aiAgyCli: "Antigravity (agy)",
    aiOpencodeCli: "OpenCode",
    aiGeminiCli: "Gemini CLI",
    aiCliDetected: "Detectado en tu equipo",
    aiCliNotFound: "No instalado",
    aiCliDesc:
      "Usa tus CLIs locales de IA (Claude Code, Codex, Antigravity, OpenCode o Gemini) para analizar toda la conversación sin API keys manuales.",
    aiCliSectionTitle: "CLIs de IA locales",
    aiCliSectionHelp:
      "Configura y verifica cualquiera de tus herramientas locales autenticadas. BranFlow las usa para extraer action items, mejorar notas y responder preguntas.",
    aiOtherEnginesTitle: "Otros motores",
    aiCliActiveBadge: "Activo",
    aiCliUseEngine: "Usar",
    aiCliVerify: "Verificar",
    aiCliVerifying: "Verificando...",
    aiCliConfigure: "Configurar",
    aiCliHideConfig: "Ocultar",
    aiCliRefreshList: "Volver a detectar",
    aiCliBinaryLabel: "Binario o ruta personalizada (opcional)",
    aiCliModelLabel: "Modelo (opcional)",
    aiCliExtraArgsLabel: "Argumentos extra (opcional)",
    aiCliVerifyOk: (ms: number, reply: string) =>
      `Verificado (${ms} ms) · Respuesta: «${reply}»`,
    toastExtractedWithEngine: (added: number, engine: string) =>
      added > 0
        ? `Se extrajeron ${added} action items con ${engine}.`
        : `Análisis completo (${engine}): no se encontraron nuevos action items.`,
    toastActionSplit: "Action item dividido en 2 para revisión.",
    toastActionsMerged: "Action items fusionados en un solo ticket.",
    saving: "Guardando...",
    saved: "Guardado",
    copyMarkdownTitle: "Copiar nota en Markdown",
    copy: "Copiar",
    copied: "Copiado",
    exportMarkdownTitle: "Exportar a archivo Markdown (.md)",
    deleteMeetingTitle: "Eliminar llamada",
    deleteMeetingConfirmTitle: "¿Eliminar esta llamada?",
    deleteMeetingConfirmBody: (title: string) =>
      `Se eliminarán permanentemente «${title}», sus notas, su transcripción y sus action items. Esta acción no se puede deshacer.`,
    deleteMeetingConfirmBtn: "Eliminar llamada",
    deletingMeeting: "Eliminando…",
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
    stoppingRecording: "Finalizando…",
    pause: "Pausar",
    resume: "Reanudar",
    muteMicTitle: "Silenciar solo mi micrófono (⌘⇧M) — sigue grabando la llamada",
    unmuteMicTitle: "Activar mi micrófono (⌘⇧M)",
    micMutedShort: "Mic silenciado",
    filteredMicTooltip: (n: number) =>
      `${n} ${n === 1 ? "voz externa ignorada" : "voces externas ignoradas"} en la habitación`,
    deleteSegmentTitle: "Eliminar este turno de la transcripción",
    toastSegmentDeleted: "Turno eliminado de la transcripción.",
    toastMicMuted: "Micrófono silenciado (el audio de la llamada sigue grabándose).",
    toastMicUnmuted: "Micrófono reactivado.",
    voiceFilterTitle: "Filtrar voces de la habitación («Solo mi voz»)",
    voiceFilterBody:
      "Graba una muestra de 6 segundos de tu voz para que el micrófono ignore a otras personas hablando en la habitación.",
    voiceFilterEnrolled: (secs: number) =>
      `Huella de voz activa (${secs.toFixed(1)}s calibrados)`,
    voiceFilterNotEnrolled: "Sin huella de voz calibrada",
    voiceFilterEnrollBtn: "Calibrar mi voz (6s)",
    voiceFilterReenrollBtn: "Recalibrar (6s)",
    voiceFilterClearBtn: "Borrar huella",
    voiceFilterRecordingPrompt:
      "Lee en voz normal cerca del micrófono: «Hola, esta es una prueba de mi voz para que BranFlow reconozca cuándo hablo yo durante mis llamadas.»",
    voiceFilterRecordingProgress: (elapsed: number, total: number) =>
      `Escuchando tu voz… ${elapsed.toFixed(1)}s / ${total.toFixed(0)}s`,
    voiceFilterStrictnessLabel: "Exigencia de coincidencia con tu voz",
    voiceFilterStrictnessRelaxed: "Más tolerante",
    voiceFilterStrictnessStrict: "Más estricto",
    micProximityLabel: "Filtro de cercanía del micrófono (ignora voces lejanas)",
    micProximityOff: "Desactivado",
    micProximityLow: "Suave",
    micProximityMed: "Medio",
    micProximityHigh: "Estricto",
    toastVoiceprintSaved: "Huella de voz guardada. Las voces externas de la habitación serán ignoradas.",
    toastVoiceprintCleared: "Huella de voz eliminada.",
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
    bulkSelectAll: "Seleccionar todo",
    bulkSelectedCount: (n: number) =>
      n === 1 ? "1 seleccionada" : `${n} seleccionadas`,
    bulkClearSelection: "Limpiar",
    bulkApprove: "Aprobar",
    bulkMarkPending: "Por revisar",
    bulkAssignPlaceholder: "Asignar a...",
    bulkPriorityPlaceholder: "Prioridad...",
    bulkAddLabelPlaceholder: "Etiqueta...",
    bulkAddLabelBtn: "Etiquetar",
    bulkDelete: (n: number) => `Eliminar (${n})`,
    bulkSelectItemAria: "Seleccionar action item",
    toastBulkUpdated: (n: number) =>
      `Se actualizaron ${n} action ${n === 1 ? "item" : "items"}.`,
    toastBulkDeleted: (n: number) =>
      `Se eliminaron ${n} action ${n === 1 ? "item" : "items"}.`,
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
      "Conecta tus proveedores usando tu CLI local o servidores MCP, sin copiar access tokens. El repositorio o proyecto se elige en cada conversación.",
    integrationsTransportLabel: "Modo de conexión",
    integrationsTestConnection: "Probar conexión",
    integrationsTesting: "Probando...",
    integrationsConnectedAs: (name: string, detail: string) =>
      detail ? `Conectado como ${name} (${detail})` : `Conectado como ${name}`,
    integrationsSelectTarget: "Seleccionar repositorio o proyecto...",
    integrationsDefaultLabels: "Etiquetas predeterminadas (opcional)",
    integrationsDefaultLabelsPlaceholder: "branflow, meeting",
    integrationsEnabledLabel: "Habilitado",
    integrationsFutureNote:
      "Arquitectura basada en CLI y MCP lista para sumar nuevos proveedores (Jira, Notion, Asana, etc.) sin cambios en el flujo de revisión.",
    linkProjectAction: "Vincular repo / proyecto",
    linkProjectTitle: "Repositorio o proyecto de esta conversación",
    linkProjectSubtitle:
      "Asocia esta llamada a un repositorio de GitHub o un equipo/proyecto de Linear para crear tickets en un clic.",
    linkProjectSearchPlaceholder: "Filtrar repositorios o proyectos...",
    linkProjectUnlink: "Quitar vínculo",
    linkProjectEmpty: "No se encontraron repositorios o proyectos.",
    linkProjectManualHint: "Usar destino manual",
    linkProjectAlsoBind: "Vincular este destino a esta conversación",
    linkProjectConfigureProvider: "Configurar proveedor",
    linkProjectLinkedToast: (name: string) => `Conversación vinculada a ${name}.`,
    linkProjectUnlinkedToast: "Vínculo de proyecto eliminado.",
    targetKindRepo: "Repo",
    targetKindTeam: "Equipo",
    targetKindProject: "Proyecto",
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
    cleanupTranscriptBtn: "Limpiar",
    cleanupTranscriptTitle:
      "Corregir errores de transcripción, términos técnicos y ruido con IA (puedes deshacer)",
    cleaningTranscript: "Limpiando...",
    cleanupUndoBanner: "Transcripción mejorada con IA",
    cleanupUndoBtn: "Deshacer",
    transcriptVerClean: "Limpia",
    transcriptVerCompare: "Comparar",
    transcriptVerOriginal: "Original",
    transcriptOriginalReadonlyHint: "Versión original guardada antes de la limpieza",
    transcriptEditedTag: "Corregido",
    transcriptRemovedTag: "Eliminado en limpieza",
    transcriptUseOriginalBtn: "Usar original",
    transcriptRestoreTurnBtn: "Restaurar",
    transcriptRestoreAllTitle: "Restaurar toda la transcripción original",
    toastSegmentRestored: "Turno original restaurado.",
    toastTranscriptCleaned: (edited: number, deleted: number, engine: string) =>
      edited === 0 && deleted === 0
        ? `Transcripción revisada (${engine}): ya estaba limpia.`
        : `Transcripción mejorada (${engine}): ${edited} corregidos${
            deleted > 0 ? `, ${deleted} de ruido eliminados` : ""
          }.`,
    toastTranscriptUndone: "Transcripción original restaurada.",
    customVocabLabel: "Glosario / vocabulario personalizado (opcional)",
    customVocabHelp:
      "Nombres de personas, productos, proyectos o términos técnicos (separados por coma). Ayuda tanto a Whisper en vivo como a la limpieza con IA.",
    customVocabPlaceholder:
      "BranFlow, Linear, GitHub, PR, deploy, sprint, Sofía, Mateo",
    autoCleanupTitle: "Limpiar transcripción automáticamente al detener grabación",
    autoCleanupBody:
      "Al finalizar una llamada, revisa y corrige errores fonéticos o ruido usando tu motor de IA activo (siempre puedes deshacer).",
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
    settingsTabAi: "IA y CLIs",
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
    whisperRecommendedBadge: "Recomendado",
    whisperHardwareHint: (chip: string, ramGb: number, modelName: string) =>
      `Ideal para tu equipo (${chip} · ${ramGb} GB): ${modelName}`,
    modelReady: "Listo",
    download: "Descargar",
    aiEngineLabel: "Motor de IA (Action Items, Mejorar notas y Preguntar)",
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

    // Tray & Calendar detection
    closeToTrayTitle: "Mantener en la barra de menú al cerrar",
    closeToTrayBody:
      "Cerrar la ventana envía BranFlow a la barra de menú para seguir detectando reuniones en segundo plano.",
    settingsTabCalendar: "Calendario",
    calendarIntro:
      "Detecta reuniones próximas en tu calendario de macOS (iCloud, Google Calendar o Exchange sincronizados) y pregunta si quieres grabarlas.",
    calendarEnableTitle: "Detectar reuniones del calendario",
    calendarEnableBody:
      "Muestra un aviso flotante cuando esté por iniciar una reunión para comenzar a grabar en un clic.",
    calendarPermissionLabel: "Calendario de macOS",
    calendarPermAuthorized: "Conectado",
    calendarPermNotDetermined: "Pendiente de permiso",
    calendarPermDenied: "Acceso denegado",
    calendarPermUnsupported: "No disponible en esta plataforma",
    calendarRequestPermission: "Conectar calendario",
    calendarOpenMacPrivacy: "Abrir Privacidad de macOS",
    calendarSyncNow: "Sincronizar ahora",
    calendarLeadTimeLabel: "Avisar antes de iniciar",
    calendarLeadOption: (mins: number) =>
      mins === 0 ? "Al momento de iniciar" : `${mins} min antes`,
    calendarTimeoutLabel: "Ocultar aviso automáticamente si no respondes",
    calendarTimeoutOption: (secs: number) => `Después de ${secs} segundos`,
    calendarOnlyMeetingsTitle: "Solo eventos con enlace de llamada o invitados",
    calendarOnlyMeetingsBody:
      "Omite bloques personales sin invitados ni enlace de Google Meet, Zoom o Teams.",
    calendarIcsLabel: "URLs de calendario ICS opcionales (una por línea)",
    calendarIcsHelp:
      "Útil si usas Google Calendar u Outlook solo en el navegador sin sincronizarlo con Calendario de macOS.",
    calendarIcsPlaceholder: "https://calendar.google.com/calendar/ical/.../basic.ics",
    calendarTestPrompt: "Probar aviso flotante",
    calendarUpcomingCount: (n: number) =>
      n === 0
        ? "Sin reuniones próximas en las siguientes 24 h"
        : `${n} ${n === 1 ? "reunión próxima" : "reuniones próximas"} en 24 h`,
    sidebarUpcomingHeading: "Próxima reunión",
    sidebarConnectCalendar: "Conectar calendario",
    sidebarConnectCalendarHint: "Detecta tus reuniones y avisa para grabar",
    promptEyebrow: "Reunión en tu calendario",
    promptStartsInMins: (m: number) =>
      m <= 0 ? "Empieza ahora" : m === 1 ? "Empieza en 1 min" : `Empieza en ${m} min`,
    promptInProgress: "En curso",
    promptQuestion: "¿Quieres grabar y transcribir esta llamada?",
    promptRecordCta: "Grabar llamada",
    promptDismissCta: "Ignorar",
    promptAutoCloseSecs: (s: number) => `Se oculta en ${s}s`,
    promptPausedOnHover: "Pausado",
    toastCalendarStarted: (title: string) => `Grabando «${title}» desde tu calendario.`,
    toastCalendarTestShown: "Mostrando aviso de prueba en la esquina superior derecha.",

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
    recWarnNoWhisperModel:
      "No hay ningún modelo Whisper descargado todavía. Descarga un modelo en Ajustes para transcribir automáticamente.",
    recWarnVoiceprintRelaxed:
      "«Solo mi voz» rechazó 5 intervenciones del micrófono (micrófono distinto o calibración) y se desactivó temporalmente en esta llamada para no perder tu voz. Recalibra en Ajustes → Audio.",
    recWarnMicSilentTcc:
      "Tu micrófono solo envía silencio. Revisa Ajustes del Sistema → Privacidad y seguridad → Micrófono para BranFlow.",
    recWarnWorkerStopped:
      "El proceso de transcripción se detuvo inesperadamente. Detén y reinicia la grabación.",
    recWarnMicStartError: (detail: string) => `Micrófono: ${detail}`,
    recWarnSystemAudioStartError: (detail: string) =>
      `Audio del sistema: ${detail}`,
    recWarnWhisperError: (detail: string) => `Error al transcribir: ${detail}`,
    recWarnSaveSegmentError: (detail: string) =>
      `Error al guardar la transcripción: ${detail}`,
    detectedCallTitle: (app: string, time: string) =>
      `Llamada en ${app} (${time})`,
    newMeetingDefaultTitle: "Nueva llamada",
    otherCall: "Otra llamada",
    callFallback: "Llamada",
    exportFallbackName: "llamada",

    // App Updates
    updatesSectionTitle: "Actualizaciones",
    updatesCurrentVersion: (v: string) => `Versión instalada: v${v}`,
    updatesCheckBtn: "Buscar actualizaciones",
    updatesChecking: "Buscando actualizaciones…",
    updatesUpToDate: "Ya tienes la versión más reciente.",
    updatesAvailable: (v: string) => `BranFlow v${v} disponible`,
    updatesInstallBtn: "Actualizar y reiniciar",
    updatesDownloading: (pct: number | null) =>
      pct !== null
        ? `Descargando actualización (${pct}%)…`
        : "Descargando actualización…",
    updatesInstalling: "Instalando y reiniciando…",
    updatesRecordingBlocked:
      "Detén la grabación actual antes de instalar la actualización.",
    updatesCheckError: (e: string) =>
      `No se pudieron comprobar actualizaciones: ${e}`,
    updatesInstallError: (e: string) =>
      `No se pudo instalar la actualización: ${e}`,
    updatesDismiss: "Más tarde",
    toastCalendarConnected: "Calendario de macOS conectado.",
    toastCalendarDenied:
      "Permiso de calendario bloqueado. Habilita BranFlow en Ajustes del Sistema → Privacidad → Calendarios.",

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
        name: "Whisper Base",
        description:
          "Muy ligero y rápido para empezar en cualquier equipo.",
      },
      small: {
        name: "Whisper Small",
        description:
          "Alta precisión multilingüe con excelente manejo de terminología técnica.",
      },
      "large-v3-turbo-q5": {
        name: "Whisper Large v3 Turbo (Q5)",
        description:
          "Rápido y compacto en Apple Silicon. Buen equilibrio si tienes 8–16 GB de memoria.",
      },
      "large-v3-turbo-q8": {
        name: "Whisper Large v3 Turbo (Q8)",
        description:
          "Versión de 8 bits casi sin pérdida: más nítido que Q5 manteniendo gran velocidad.",
      },
      "large-v3-q5": {
        name: "Whisper Large v3 Completo (Q5)",
        description:
          "Modelo completo (32 capas vs. 4 en Turbo): mucho más preciso en Spanglish, acentos y nombres técnicos.",
      },
      "large-v3": {
        name: "Whisper Large v3 Completo (Máxima precisión)",
        description:
          "Sin cuantizar para la máxima precisión posible. Recomendado en Apple Silicon con 16+ GB de memoria.",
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
    tabActions: (n: number) => (n > 0 ? `Action Items (${n})` : "Action Items"),
    tabSplit: "Split",
    extractActionsDock: "Extract actions",
    postRecordingPrompt:
      "Recording finished. Choose your next steps for this call:",
    postRecordingTitle: "Recording finished",
    postRecordingMeta: (n: number) =>
      `${n} ${n === 1 ? "turn ready" : "turns ready"}`,
    postRecCleanTranscript: "Clean up transcript",
    postRecCleanedDone: "Transcript cleaned",
    postRecEnhanceNotes: "Enhance notes",
    postRecEnhancedDone: "Notes enhanced",
    postRecExtractActions: "Extract actions",
    postRecExtractedDone: (n: number) => `${n} actions`,
    dismissBanner: "Dismiss",
    actionsFilterAll: "All",
    actionsFilterPending: "To review",
    actionsFilterApproved: "Approved",
    actionsFilterCreated: "Tickets",
    actionSplit: "Split",
    actionSplitTitle: "Split this action item into two separate tickets",
    actionMergeSelected: (n: number) => `Merge (${n})`,
    actionMergeTitle: "Merge selected action items into a single ticket",
    actionJumpToQuote: "Jump to transcript",
    actionEngineLabel: "Analysis engine",
    actionLangLabel: "Action items language",
    actionLangTranscript: "Language: Transcript",
    actionContextLabel: "Focus context for action items",
    actionContextPlaceholder:
      "Optional focus: e.g. Only technical tasks or items assigned to me; ignore design or logistics…",
    actionContextDefaultHint: "Using default context from Settings (refine it here if needed)",
    actionContextClear: "Clear context",
    settingsActionContextTitle: "Default context for action item extraction",
    settingsActionContextHelp:
      "Describe your role, team, or what commitments matter to you. BranFlow automatically applies this relevance filter when extracting action items so irrelevant tasks are excluded.",
    settingsActionContextPlaceholder:
      "e.g. I'm Backend Tech Lead on the platform team. Only extract technical tasks, bugs, or commitments for me or backend; ignore marketing, design, or status updates.",
    aiClaudeCli: "Claude Code",
    aiCodexCli: "Codex CLI",
    aiAgyCli: "Antigravity (agy)",
    aiOpencodeCli: "OpenCode",
    aiGeminiCli: "Gemini CLI",
    aiCliDetected: "Detected on your Mac",
    aiCliNotFound: "Not installed",
    aiCliDesc:
      "Uses your local AI CLIs (Claude Code, Codex, Antigravity, OpenCode, or Gemini) to analyze calls with no manual API keys.",
    aiCliSectionTitle: "Local AI CLIs",
    aiCliSectionHelp:
      "Configure and verify your locally authenticated CLI tools. BranFlow uses the active engine for Action Items, Enhance notes, and Ask.",
    aiOtherEnginesTitle: "Other engines",
    aiCliActiveBadge: "Active",
    aiCliUseEngine: "Use",
    aiCliVerify: "Verify",
    aiCliVerifying: "Verifying...",
    aiCliConfigure: "Configure",
    aiCliHideConfig: "Hide",
    aiCliRefreshList: "Re-scan CLIs",
    aiCliBinaryLabel: "Custom binary or path (optional)",
    aiCliModelLabel: "Model (optional)",
    aiCliExtraArgsLabel: "Extra CLI arguments (optional)",
    aiCliVerifyOk: (ms: number, reply: string) =>
      `Verified (${ms} ms) · Reply: “${reply}”`,
    toastExtractedWithEngine: (added: number, engine: string) =>
      added > 0
        ? `Extracted ${added} action items using ${engine}.`
        : `Analysis complete (${engine}): no new action items found.`,
    toastActionSplit: "Action item split into 2 items for review.",
    toastActionsMerged: "Merged selected action items into a single ticket.",
    saving: "Saving...",
    saved: "Saved",
    copyMarkdownTitle: "Copy note as Markdown",
    copy: "Copy",
    copied: "Copied",
    exportMarkdownTitle: "Export to Markdown file (.md)",
    deleteMeetingTitle: "Delete call",
    deleteMeetingConfirmTitle: "Delete this call?",
    deleteMeetingConfirmBody: (title: string) =>
      `“${title}”, along with its notes, transcript, and action items, will be permanently deleted. This action cannot be undone.`,
    deleteMeetingConfirmBtn: "Delete call",
    deletingMeeting: "Deleting…",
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
    stoppingRecording: "Finalizing…",
    pause: "Pause",
    resume: "Resume",
    muteMicTitle: "Mute only my microphone (⌘⇧M) — call audio keeps recording",
    unmuteMicTitle: "Unmute my microphone (⌘⇧M)",
    micMutedShort: "Mic muted",
    filteredMicTooltip: (n: number) =>
      `${n} background ${n === 1 ? "voice ignored" : "voices ignored"} in the room`,
    deleteSegmentTitle: "Delete this turn from transcript",
    toastSegmentDeleted: "Turn removed from transcript.",
    toastMicMuted: "Microphone muted (remote call audio keeps recording).",
    toastMicUnmuted: "Microphone unmuted.",
    voiceFilterTitle: "Filter background room voices (“Only my voice”)",
    voiceFilterBody:
      "Record a 6-second sample of your voice so the microphone automatically ignores other people speaking in the room.",
    voiceFilterEnrolled: (secs: number) =>
      `Voiceprint active (${secs.toFixed(1)}s enrolled)`,
    voiceFilterNotEnrolled: "No voiceprint calibrated yet",
    voiceFilterEnrollBtn: "Calibrate my voice (6s)",
    voiceFilterReenrollBtn: "Recalibrate (6s)",
    voiceFilterClearBtn: "Clear voiceprint",
    voiceFilterRecordingPrompt:
      "Speak normally near your mic: “Hello, this is a short sample of my voice so BranFlow knows when I am speaking during my calls.”",
    voiceFilterRecordingProgress: (elapsed: number, total: number) =>
      `Listening to your voice… ${elapsed.toFixed(1)}s / ${total.toFixed(0)}s`,
    voiceFilterStrictnessLabel: "Voiceprint match strictness",
    voiceFilterStrictnessRelaxed: "More permissive",
    voiceFilterStrictnessStrict: "Stricter",
    micProximityLabel: "Microphone proximity gate (ignores distant voices)",
    micProximityOff: "Off",
    micProximityLow: "Light",
    micProximityMed: "Medium",
    micProximityHigh: "Strong",
    toastVoiceprintSaved: "Voiceprint saved. Other voices in the room will be ignored.",
    toastVoiceprintCleared: "Voiceprint removed.",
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
    bulkSelectAll: "Select all",
    bulkSelectedCount: (n: number) =>
      n === 1 ? "1 selected" : `${n} selected`,
    bulkClearSelection: "Clear",
    bulkApprove: "Approve",
    bulkMarkPending: "To review",
    bulkAssignPlaceholder: "Assign to...",
    bulkPriorityPlaceholder: "Priority...",
    bulkAddLabelPlaceholder: "Label...",
    bulkAddLabelBtn: "Tag",
    bulkDelete: (n: number) => `Delete (${n})`,
    bulkSelectItemAria: "Select action item",
    toastBulkUpdated: (n: number) =>
      `Updated ${n} action ${n === 1 ? "item" : "items"}.`,
    toastBulkDeleted: (n: number) =>
      `Deleted ${n} action ${n === 1 ? "item" : "items"}.`,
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
      "Connect your providers using local CLIs or MCP servers, with no manual access tokens. You pick the repository or project per conversation.",
    integrationsTransportLabel: "Connection mode",
    integrationsTestConnection: "Test connection",
    integrationsTesting: "Testing...",
    integrationsConnectedAs: (name: string, detail: string) =>
      detail ? `Connected as ${name} (${detail})` : `Connected as ${name}`,
    integrationsSelectTarget: "Select repository or project...",
    integrationsDefaultLabels: "Default labels (optional)",
    integrationsDefaultLabelsPlaceholder: "branflow, meeting",
    integrationsEnabledLabel: "Enabled",
    integrationsFutureNote:
      "CLI & MCP provider architecture ready for future trackers (Jira, Notion, Asana, etc.) without changing the review flow.",
    linkProjectAction: "Link repo / project",
    linkProjectTitle: "Repository or project for this conversation",
    linkProjectSubtitle:
      "Bind this call to a GitHub repository or a Linear team/project to create tickets in one click.",
    linkProjectSearchPlaceholder: "Filter repositories or projects...",
    linkProjectUnlink: "Unlink",
    linkProjectEmpty: "No repositories or projects found.",
    linkProjectManualHint: "Use manual target",
    linkProjectAlsoBind: "Link this destination to this conversation",
    linkProjectConfigureProvider: "Configure provider",
    linkProjectLinkedToast: (name: string) => `Conversation linked to ${name}.`,
    linkProjectUnlinkedToast: "Project link removed.",
    targetKindRepo: "Repo",
    targetKindTeam: "Team",
    targetKindProject: "Project",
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
    cleanupTranscriptBtn: "Clean up",
    cleanupTranscriptTitle:
      "Fix speech-to-text errors, technical terms, and noise with AI (undoable)",
    cleaningTranscript: "Cleaning...",
    cleanupUndoBanner: "Transcript polished with AI",
    cleanupUndoBtn: "Undo",
    transcriptVerClean: "Cleaned",
    transcriptVerCompare: "Compare",
    transcriptVerOriginal: "Original",
    transcriptOriginalReadonlyHint: "Preserved original transcript before cleanup",
    transcriptEditedTag: "Edited",
    transcriptRemovedTag: "Removed in cleanup",
    transcriptUseOriginalBtn: "Use original",
    transcriptRestoreTurnBtn: "Restore",
    transcriptRestoreAllTitle: "Restore full original transcript",
    toastSegmentRestored: "Original turn restored.",
    toastTranscriptCleaned: (edited: number, deleted: number, engine: string) =>
      edited === 0 && deleted === 0
        ? `Transcript reviewed (${engine}): already clean.`
        : `Transcript improved (${engine}): ${edited} fixed${
            deleted > 0 ? `, ${deleted} noise turns removed` : ""
          }.`,
    toastTranscriptUndone: "Original transcript restored.",
    customVocabLabel: "Custom glossary / vocabulary (optional)",
    customVocabHelp:
      "Team names, product names, or technical jargon (comma-separated). Improves both live Whisper accuracy and AI transcript cleanup.",
    customVocabPlaceholder:
      "BranFlow, Linear, GitHub, PR, deploy, sprint, Sofia, Mateo",
    autoCleanupTitle: "Auto-clean transcript when recording stops",
    autoCleanupBody:
      "Automatically repairs phonetic errors and noise using your active AI engine after finishing a call (always undoable).",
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
    settingsTabAi: "AI & CLIs",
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
    whisperRecommendedBadge: "Recommended",
    whisperHardwareHint: (chip: string, ramGb: number, modelName: string) =>
      `Best fit for your Mac (${chip} · ${ramGb} GB): ${modelName}`,
    modelReady: "Ready",
    download: "Download",
    aiEngineLabel: "AI engine (Action Items, Enhance notes & Ask)",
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

    // Tray & Calendar detection
    closeToTrayTitle: "Keep running in menu bar when closing window",
    closeToTrayBody:
      "Closing the window hides BranFlow to the menu bar tray so calendar detection keeps running in the background.",
    settingsTabCalendar: "Calendar",
    calendarIntro:
      "Detects upcoming meetings from macOS Calendar (synced iCloud, Google Calendar, or Exchange accounts) and asks if you want to record.",
    calendarEnableTitle: "Detect calendar meetings",
    calendarEnableBody:
      "Shows a floating prompt right before a meeting starts so you can start recording in one click.",
    calendarPermissionLabel: "macOS Calendar",
    calendarPermAuthorized: "Connected",
    calendarPermNotDetermined: "Permission needed",
    calendarPermDenied: "Access denied",
    calendarPermUnsupported: "Unavailable on this platform",
    calendarRequestPermission: "Connect calendar",
    calendarOpenMacPrivacy: "Open macOS Privacy",
    calendarSyncNow: "Sync now",
    calendarLeadTimeLabel: "Prompt before meeting starts",
    calendarLeadOption: (mins: number) =>
      mins === 0 ? "Right at start time" : `${mins} min before`,
    calendarTimeoutLabel: "Auto-dismiss prompt if unanswered",
    calendarTimeoutOption: (secs: number) => `After ${secs} seconds`,
    calendarOnlyMeetingsTitle: "Only events with video link or attendees",
    calendarOnlyMeetingsBody:
      "Skips solo calendar blocks without attendees or a Google Meet, Zoom, or Teams link.",
    calendarIcsLabel: "Optional ICS calendar URLs (one per line)",
    calendarIcsHelp:
      "Helpful if you use Google Calendar or Outlook in the browser without syncing it to macOS Calendar.",
    calendarIcsPlaceholder: "https://calendar.google.com/calendar/ical/.../basic.ics",
    calendarTestPrompt: "Test floating prompt",
    calendarUpcomingCount: (n: number) =>
      n === 0
        ? "No upcoming meetings in the next 24h"
        : `${n} upcoming ${n === 1 ? "meeting" : "meetings"} in 24h`,
    sidebarUpcomingHeading: "Up next",
    sidebarConnectCalendar: "Connect calendar",
    sidebarConnectCalendarHint: "Detect meetings and prompt to record",
    promptEyebrow: "Calendar meeting",
    promptStartsInMins: (m: number) =>
      m <= 0 ? "Starting now" : m === 1 ? "Starts in 1 min" : `Starts in ${m} min`,
    promptInProgress: "In progress",
    promptQuestion: "Would you like to record and transcribe this call?",
    promptRecordCta: "Record call",
    promptDismissCta: "Ignore",
    promptAutoCloseSecs: (s: number) => `Closes in ${s}s`,
    promptPausedOnHover: "Paused",
    toastCalendarStarted: (title: string) => `Recording “${title}” from your calendar.`,
    toastCalendarTestShown: "Showing test prompt in the top-right corner.",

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
    recWarnNoWhisperModel:
      "No Whisper model downloaded yet. Download a model in Settings to transcribe automatically.",
    recWarnVoiceprintRelaxed:
      "“Only my voice” rejected 5 microphone turns (different mic or calibration) and was temporarily relaxed for this call so your voice isn't lost. Recalibrate in Settings → Audio.",
    recWarnMicSilentTcc:
      "Your microphone is sending pure silence. Check macOS System Settings → Privacy & Security → Microphone for BranFlow.",
    recWarnWorkerStopped:
      "The transcription worker stopped unexpectedly. Please stop and restart recording.",
    recWarnMicStartError: (detail: string) => `Microphone: ${detail}`,
    recWarnSystemAudioStartError: (detail: string) => `System audio: ${detail}`,
    recWarnWhisperError: (detail: string) => `Transcription error: ${detail}`,
    recWarnSaveSegmentError: (detail: string) =>
      `Error saving transcript: ${detail}`,
    detectedCallTitle: (app: string, time: string) => `${app} call (${time})`,
    newMeetingDefaultTitle: "New call",
    otherCall: "Other call",
    callFallback: "Call",
    exportFallbackName: "call",

    // App Updates
    updatesSectionTitle: "Updates",
    updatesCurrentVersion: (v: string) => `Installed version: v${v}`,
    updatesCheckBtn: "Check for updates",
    updatesChecking: "Checking for updates…",
    updatesUpToDate: "You're on the latest version.",
    updatesAvailable: (v: string) => `BranFlow v${v} available`,
    updatesInstallBtn: "Update & restart",
    updatesDownloading: (pct: number | null) =>
      pct !== null ? `Downloading update (${pct}%)…` : "Downloading update…",
    updatesInstalling: "Installing & restarting…",
    updatesRecordingBlocked:
      "Stop the active recording before installing the update.",
    updatesCheckError: (e: string) => `Could not check for updates: ${e}`,
    updatesInstallError: (e: string) => `Update installation failed: ${e}`,
    updatesDismiss: "Later",
    toastCalendarConnected: "macOS Calendar connected.",
    toastCalendarDenied:
      "Calendar access is blocked. Enable BranFlow in System Settings → Privacy → Calendars.",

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
        name: "Whisper Base",
        description:
          "Lightweight and fast to get started on any Mac.",
      },
      small: {
        name: "Whisper Small",
        description:
          "High multilingual accuracy with strong technical vocabulary handling.",
      },
      "large-v3-turbo-q5": {
        name: "Whisper Large v3 Turbo (Q5)",
        description:
          "Fast and compact on Apple Silicon. Good balance for 8–16 GB Macs.",
      },
      "large-v3-turbo-q8": {
        name: "Whisper Large v3 Turbo (Q8)",
        description:
          "Near-lossless 8-bit Turbo: noticeably sharper than Q5 while staying very fast.",
      },
      "large-v3-q5": {
        name: "Whisper Large v3 Full (Q5)",
        description:
          "Full 32-layer model (vs. 4 in Turbo): much stronger on bilingual calls, accents, and technical terms.",
      },
      "large-v3": {
        name: "Whisper Large v3 Full (Max accuracy)",
        description:
          "Unquantized full model for the highest local accuracy. Recommended on Apple Silicon with 16+ GB RAM.",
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

function translateSingleRecordingWarning(raw: string, t: Messages): string {
  const trimmed = raw.trim();
  if (trimmed === "warning:no_whisper_model") {
    return t.recWarnNoWhisperModel;
  }
  if (trimmed === "warning:voiceprint_relaxed") {
    return t.recWarnVoiceprintRelaxed;
  }
  if (trimmed === "warning:mic_silent_tcc") {
    return t.recWarnMicSilentTcc;
  }
  if (trimmed === "warning:worker_stopped") {
    return t.recWarnWorkerStopped;
  }
  if (trimmed.startsWith("warning:mic_start_error::")) {
    return t.recWarnMicStartError(trimmed.slice("warning:mic_start_error::".length));
  }
  if (trimmed.startsWith("warning:system_audio_start_error::")) {
    return t.recWarnSystemAudioStartError(
      trimmed.slice("warning:system_audio_start_error::".length)
    );
  }
  if (trimmed.startsWith("warning:whisper_error::")) {
    return t.recWarnWhisperError(trimmed.slice("warning:whisper_error::".length));
  }
  if (trimmed.startsWith("warning:save_segment_error::")) {
    return t.recWarnSaveSegmentError(
      trimmed.slice("warning:save_segment_error::".length)
    );
  }
  return trimmed;
}

export function formatRecordingWarning(
  raw: string | null | undefined,
  t: Messages
): string | null {
  if (!raw || !raw.trim()) return null;
  return raw
    .split(" · ")
    .map((part) => translateSingleRecordingWarning(part, t))
    .filter(Boolean)
    .join(" · ");
}
