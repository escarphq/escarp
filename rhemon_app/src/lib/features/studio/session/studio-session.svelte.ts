// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { createContext, tick } from 'svelte';
import {
	applyTransaction,
	setNodeField,
	type Operation
} from '#lib/features/documents/operations.ts';
import { loadCurrentArticle, type PublishedArticle } from '#lib/features/articles/api.ts';
import { changeArticleLanguage, changeArticleSlug } from '#lib/features/articles/change-address.ts';
import { changeArticleTextKind } from '#lib/features/articles/change-text-kind.ts';
import type { Account } from '#lib/features/auth/api.ts';
import type { DraftApi, DraftMetadata, DraftTarget } from '#lib/features/drafts/api.ts';
import { hasCaptionField } from '#lib/features/documents/element-contents.ts';
import { readFactEntries, replaceFactPart, type FactPart } from '#lib/features/documents/facts.ts';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import type {
	ArticleDocument,
	AssetId,
	Breakpoint,
	DocumentNode,
	Inline,
	NodeId
} from '#lib/features/documents/types.ts';
import { listDocumentMedia } from '#lib/features/media/document-media.ts';
import { mediaApi, type LibraryMedia, type MediaApi } from '#lib/features/media/library-api.ts';
import { CommandRegistry, isApplePlatform } from '../core/commands.ts';
import { insertShape } from '../canvas/actions.ts';
import { BREAKPOINT_LABELS } from '../canvas/breakpoints.ts';
import { CanvasEditor, type TextEditRequest } from '../canvas/canvas-editor.svelte.ts';
import { createCanvasCommands } from '../canvas/commands.ts';
import { CanvasInteraction } from '../canvas/interaction.svelte.ts';
import type { Point } from '../canvas/geometry.ts';
import { insertTextAt } from '../panels/insert/insertions.ts';
import { revealNodes } from '../canvas/view/framing.ts';
import { ConnectorTool } from '../connectors/connector-tool.svelte.ts';
import { ElementClipboard } from '../clipboard/element-clipboard.svelte.ts';
import { ImageCropEditor } from '../crop/image-crop-editor.svelte.ts';
import { Drawing } from '../drawing/drawing.svelte.ts';
import { DraftSync } from '../drafts/draft-sync.svelte.ts';
import type { OpenServices, StudioOpening } from '../drafts/open-document.ts';
import { STUDIO_ROUTES, type EditorRoutes } from '../editor-routes.ts';
import { checkDocument, type Diagnostic } from '../checks/diagnostics.ts';
import { resolveElement } from '../elements/registry.ts';
import { StudioFormulas } from '../formulas/studio-formulas.svelte.ts';
import { CanvasUploads } from '../media/canvas-uploads.svelte.ts';
import { findFigureSpot, insertFigure, type InsertionSpot } from '../media/figures.ts';
import { ProfilePage } from '../profile/profile-page.svelte.ts';
import { StudioMedia } from '../media/studio-media.svelte.ts';
import { StudioSources } from '../sources/studio-sources.svelte.ts';
import type { CopiedStyle } from '../style/style-clipboard.ts';
import { createSessionTableEditor } from '../table/session-table-editor.ts';
import { replaceCellContent } from '../table/table-cells.ts';
import type { TableEditor } from '../table/table-editor.svelte.ts';
import { findTableCell, isTableNode } from '../table/table-model.ts';
import type { TextEditor, TextEditResult } from '../text/text-editor.svelte.ts';
import { PublishedAddress } from './published-address.svelte.ts';
import { PublishedTextKind } from './published-text-kind.svelte.ts';
import { createStudioCommands } from './studio-commands.ts';
import { getLayerTreeState } from '../panels/layers/layer-tree-state.svelte.ts';
import {
	readLayerView,
	readSingleKeyShortcuts,
	storeSingleKeyShortcuts
} from './studio-preferences.ts';
import {
	readStoredTheme,
	storeTheme,
	SystemColorScheme,
	type StudioTheme,
	type StudioThemePreference
} from './studio-theme.ts';
import { findTool, type ToolId } from './tools.ts';
import { describePlainTitle, findTitleHeading, type PlainTitle } from './document-info.ts';
import { listDocumentIdentities } from './document-identity.ts';

export { BREAKPOINT_LABELS };

export type { StudioTheme, StudioThemePreference };
export type LeftPanelTab = 'layers' | 'insert' | 'assets';
export type InspectorTab = 'design' | 'content' | 'document';
export type ArtboardTheme = 'light' | 'dark';
export type AssetsView = 'document' | 'own' | 'public';

export interface MediaDialogRequest {
	kind: 'release' | 'delete';
	mediaId: AssetId;
}

export interface MediaChoice {
	purpose: string;
	apply: (media: LibraryMedia) => void;
}

export interface PanelLayout {
	leftOpen: boolean;
	leftWidth: number;
	leftTab: LeftPanelTab;
	inspectorOpen: boolean;
	inspectorWidth: number;
	inspectorTab: InspectorTab;
}

export interface ViewOptions {
	rulers: boolean;
	dotGrid: boolean;
	artboardTheme: ArtboardTheme;
}

export interface Guide {
	id: number;
	axis: 'x' | 'y';
	position: number;
}

export interface ContextMenuRequest {
	x: number;
	y: number;
	targetId: NodeId | undefined;
}

export const PANEL_WIDTH_LIMITS = {
	left: { min: 208, max: 440, initial: 264 },
	inspector: { min: 240, max: 420, initial: 288 }
} as const;

export interface StudioSessionOptions {
	opening: StudioOpening;
	services: Omit<OpenServices, 'createDocument'>;
	routes?: EditorRoutes;
	mediaApi?: MediaApi;
	onBound: (target: DraftTarget, draft: DraftMetadata) => void;
	onSignedIn: (account: Account) => void;
	reopen: (takeOver?: boolean) => void;
	reloadAfterRedaction: () => void;
	redactionReloaded?: boolean;
}

const TEXT_EDIT_LABELS = {
	get content() {
		return m.studio_edit_heading();
	},
	get blocks() {
		return m.studio_edit_text();
	},
	get caption() {
		return m.studio_edit_caption();
	},
	get cell() {
		return m.studio_edit_cell();
	},
	get entries() {
		return m.studio_edit_facts();
	},
	get fact() {
		return m.studio_edit_facts();
	}
} as const;

type ChangedText = Extract<TextEditResult, { kind: 'changed' }>;

function describeFactChange(
	{ id, elementId, part }: TextEditRequest,
	node: DocumentNode,
	content: Inline[]
): Operation | undefined {
	const entries = readFactEntries(node);
	if (elementId === undefined || part === undefined) return undefined;
	if (!entries.some((entry) => entry.id === elementId)) return undefined;
	return setNodeField(id, 'entries', replaceFactPart(entries, elementId, part, content));
}

function describeTextChange(
	document: ArticleDocument,
	request: TextEditRequest,
	result: ChangedText
): Operation | undefined {
	const { id, elementId } = request;
	if (!Object.hasOwn(document.nodes, id)) return undefined;
	const node = document.nodes[id];
	if (result.field === 'fact') return describeFactChange(request, node, result.value);
	if (result.field !== 'cell') return setNodeField(id, result.field, result.value);
	if (elementId === undefined || !isTableNode(node) || !findTableCell(node, elementId)) {
		return undefined;
	}
	return setNodeField(id, 'rows', replaceCellContent(node, elementId, result.value).rows);
}

export class StudioSession {
	readonly article: PublishedArticle | null;
	readonly profile: ProfilePage | null;
	readonly publishedAddress: PublishedAddress | null;
	readonly publishedTextKind: PublishedTextKind | null;
	readonly routes: EditorRoutes;
	readonly sync: DraftSync;
	readonly reopen: (takeOver?: boolean) => void;
	readonly editor: CanvasEditor;
	readonly interaction: CanvasInteraction;
	readonly drawing: Drawing;
	readonly crop: ImageCropEditor;
	readonly connecting: ConnectorTool;
	readonly clipboard = new ElementClipboard(this);
	readonly commands: CommandRegistry;
	readonly media: StudioMedia;
	readonly formulas = new StudioFormulas();
	readonly sources = new StudioSources(this);
	readonly canvasUploads: CanvasUploads;
	readonly listDrafts: DraftApi['list'];
	readonly apple = isApplePlatform();

	tool = $state<ToolId>('select');
	themePreference = $state<StudioThemePreference>('system');
	readonly #colorScheme = new SystemColorScheme();
	singleKeyShortcuts = $state(true);
	canvasElement: HTMLElement | undefined;
	revealNode: ((id: NodeId) => void) | undefined;
	placeMedia: ((media: LibraryMedia) => void) | undefined;
	panels = $state<PanelLayout>({
		leftOpen: true,
		leftWidth: PANEL_WIDTH_LIMITS.left.initial,
		leftTab: 'layers',
		inspectorOpen: true,
		inspectorWidth: PANEL_WIDTH_LIMITS.inspector.initial,
		inspectorTab: 'design'
	});
	view = $state<ViewOptions>({ rulers: true, dotGrid: true, artboardTheme: 'light' });
	guides = $state.raw<readonly Guide[]>([]);
	contextMenu = $state.raw<ContextMenuRequest | undefined>();
	shortcutsOpen = $state(false);
	openArticleOpen = $state(false);
	publishOpen = $state(false);
	translationOpen = $state(false);
	draftDecisionOpen = $state(false);
	redactionNoticeOpen = $state(false);
	textNotice = $state<string | undefined>();
	uploadNotice = $state<string | undefined>();
	publishing = $state(false);
	finished = $state(false);
	assetsView = $state<AssetsView>('document');
	openMediaId = $state<AssetId | undefined>();
	chartDataId = $state<NodeId | undefined>();
	mediaChoice = $state.raw<MediaChoice | undefined>();
	copiedStyle = $state.raw<CopiedStyle | undefined>();
	lastStylePresetId = $state<string | undefined>();
	mediaDialog = $state.raw<MediaDialogRequest | undefined>();
	tableEditor = $state.raw<TableEditor | undefined>();
	#textEditor: TextEditor | undefined;
	readonly #startKey: string;

	constructor(options: StudioSessionOptions) {
		const { opening, services } = options;
		this.article = opening.article;
		this.routes = options.routes ?? STUDIO_ROUTES;
		this.profile =
			opening.start.target.kind === 'profile'
				? new ProfilePage({
						account: opening.start.account,
						published: opening.profile,
						api: services.profileDocuments,
						loadCredentials: () => services.api.loadCredentials()
					})
				: null;
		this.#startKey = opening.start.key;
		this.redactionNoticeOpen = options.redactionReloaded ?? false;
		this.reopen = options.reopen;
		this.listDrafts = services.api.list;
		this.editor = new CanvasEditor(opening.document);
		this.sync = new DraftSync({
			start: { ...opening.start, redactionReloaded: options.redactionReloaded },
			...services,
			readDocument: () => this.readCurrentDocument(),
			readTitle: () => this.title.text,
			isUntouched: () =>
				!opening.start.unsaved &&
				!this.editor.store.changed &&
				this.#readTextOperation() === undefined,
			prepareHandover: () => this.finishTextEdit(),
			onBound: options.onBound,
			onSignedIn: options.onSignedIn,
			onRedacted: () => {
				this.finished = true;
				options.reloadAfterRedaction();
			}
		});
		this.publishedAddress = opening.article
			? new PublishedAddress({
					article: opening.article,
					loadCredentials: () => services.api.loadCredentials(),
					readAccount: () => this.sync.account,
					changeLanguage: changeArticleLanguage,
					changeSlug: changeArticleSlug,
					refreshArticle: async (reference) => {
						const article = await loadCurrentArticle(fetch, reference);
						return article.ok ? article.value : undefined;
					}
				})
			: null;
		this.publishedTextKind = opening.article
			? new PublishedTextKind({
					article: opening.article,
					loadCredentials: () => services.api.loadCredentials(),
					readAccount: () => this.sync.account,
					changeTextKind: changeArticleTextKind
				})
			: null;
		this.media = new StudioMedia({
			api: options.mediaApi ?? mediaApi,
			loadCredentials: () => services.api.loadCredentials(),
			readOwner: () => this.sync.account,
			listDocumentMedia: () => listDocumentMedia(this.editor.store.committedDocument)
		});
		this.canvasUploads = new CanvasUploads(this.media.uploads, (media, spot) =>
			this.#insertUploaded(media, spot)
		);
		this.editor.store.onChange = () => this.sync.changed();
		this.interaction = new CanvasInteraction(this.editor, () => this.guides);
		this.drawing = new Drawing(this.editor, () => this.setTool('select'));
		this.crop = new ImageCropEditor(
			this.editor,
			this.media.store.resolve,
			() => this.canvasElement,
			() => void this.restoreLostFocus()
		);
		this.connecting = new ConnectorTool(this.editor, () => this.setTool('select'));
		this.interaction.pointerTools = [this.drawing, this.connecting];
		this.commands = new CommandRegistry(
			[...createCanvasCommands(this.editor), ...createStudioCommands(this)],
			this.apple,
			() => this.interaction.gesturing,
			{
				isCharacterShortcutEnabled: () => this.singleKeyShortcuts,
				restoreFocus: () => void this.restoreLostFocus()
			}
		);
	}

	get language(): string | undefined {
		if (this.publishedAddress) return this.publishedAddress.language;
		const { target } = this.sync;
		return target.kind === 'article' ? undefined : target.language;
	}

	get articleId(): string | undefined {
		if (this.article) return this.article.id;
		return this.sync.target.kind === 'article' ? this.sync.target.articleId : undefined;
	}

	get fileName(): string {
		const { target } = this.sync;
		if (target.kind === 'profile') return 'profile';
		return this.publishedAddress?.slug ?? (target.kind === 'new' ? target.slug : null) ?? 'article';
	}

	get document(): ArticleDocument {
		return this.editor.document;
	}

	get titleHeadingId(): NodeId | undefined {
		return findTitleHeading(this.document, this.editor.tree);
	}

	get title(): PlainTitle {
		return describePlainTitle(this.document, this.titleHeadingId);
	}

	listDocumentIdentities(): string[] {
		return listDocumentIdentities({
			accountId: this.sync.account.id,
			startKey: this.#startKey,
			target: this.sync.target,
			draft: this.sync.draft
		});
	}

	readCurrentDocument(): ArticleDocument {
		const document = this.editor.store.committedDocument;
		const operation = this.#readTextOperation();
		if (!operation) return document;
		return applyTransaction(document, { label: m.studio_edit_text(), operations: [operation] })
			.document;
	}

	#readTextOperation(): Operation | undefined {
		const request = this.editor.textEdit;
		if (!request) return undefined;
		const result = this.#textEditor?.read();
		if (result?.kind !== 'changed') return undefined;
		return describeTextChange(this.editor.store.committedDocument, request, result);
	}

	get theme(): StudioTheme {
		return this.#colorScheme.resolve(this.themePreference);
	}

	restoreTheme() {
		this.themePreference = readStoredTheme();
	}

	setTheme(preference: StudioThemePreference) {
		this.themePreference = preference;
		storeTheme(preference);
	}

	restorePreferences() {
		this.singleKeyShortcuts = readSingleKeyShortcuts();
		getLayerTreeState(this).view = readLayerView();
	}

	setSingleKeyShortcuts(enabled: boolean) {
		this.singleKeyShortcuts = enabled;
		storeSingleKeyShortcuts(enabled);
	}

	focusCanvas() {
		this.canvasElement?.focus({ preventScroll: true });
	}

	async restoreLostFocus() {
		await tick();
		const active = document.activeElement;
		if (active === null || active === document.body) this.focusCanvas();
	}

	toolUnavailableReason(id: ToolId): string | undefined {
		const tool = findTool(id);
		if (tool.unavailableReason) return tool.unavailableReason;
		const placesFreely = tool.shape || tool.drawing || id === 'text' || id === 'connector';
		if (placesFreely && !this.editor.editable) return this.freeLayoutReason();
		return undefined;
	}

	freeLayoutReason(): string {
		const label = BREAKPOINT_LABELS[this.editor.breakpoint];
		if (this.editor.scoped && this.editor.layoutMode !== 'inherited') {
			return m.studio_free_layout_group({ label });
		}
		return this.editor.layoutMode === 'inherited'
			? m.studio_free_layout_inherited({ label })
			: m.studio_free_layout_flow({ label });
	}

	setTool(id: ToolId) {
		if (this.toolUnavailableReason(id)) return;
		if (id === 'image') {
			this.openMediaLibrary();
			return;
		}
		const tool = findTool(id);
		this.tool = id;
		this.interaction.panTool = id === 'hand';
		this.drawing.setTool(tool.drawing);
		this.connecting.setEnabled(id === 'connector');
		this.interaction.placer = this.#findPlacer(id);
	}

	#findPlacer(id: ToolId): ((point: Point) => void) | undefined {
		const shape = findTool(id).shape;
		if (shape) {
			return (point) => {
				insertShape(this.editor, shape, point);
				this.setTool('select');
			};
		}
		if (id !== 'text') return undefined;
		return (point) => {
			this.setTool('select');
			insertTextAt(this, point);
		};
	}

	setBreakpoint(breakpoint: Breakpoint) {
		this.editor.breakpoint = breakpoint;
		this.setTool(this.toolUnavailableReason(this.tool) ? 'select' : this.tool);
	}

	check(document: ArticleDocument): Diagnostic[] {
		return [
			...checkDocument(document, (id) => this.media.store.find(id), this.formulas.find),
			...this.#checkGrowth(document)
		];
	}

	#checkGrowth(document: ArticleDocument): Diagnostic[] {
		const { editor } = this;
		if (document !== editor.document && document !== editor.store.committedDocument) return [];
		return editor.growth.map(({ id, covered }) => ({
			id: `growth-${id}`,
			severity: 'warning',
			nodeId: id,
			breakpoint: editor.breakpoint,
			message: m.studio_diagnostic_covers_elements({
				element: resolveElement(document.nodes[id]).label,
				count: covered.length
			}),
			fix: {
				label: m.studio_make_room_below(),
				run: () => void editor.makeRoomBelow(id, m.studio_make_room_below())
			}
		}));
	}

	openMediaLibrary(choice?: MediaChoice) {
		this.mediaChoice = choice;
		if (this.assetsView === 'document') this.assetsView = 'own';
		this.#showAssets(undefined);
	}

	applyMediaChoice(media: LibraryMedia) {
		const choice = this.mediaChoice;
		this.mediaChoice = undefined;
		choice?.apply(media);
	}

	openMedia(mediaId: AssetId) {
		this.#showAssets(mediaId);
	}

	closeMediaDialog(request: MediaDialogRequest) {
		if (this.mediaDialog === request) this.mediaDialog = undefined;
	}

	#showAssets(mediaId: AssetId | undefined) {
		this.panels.leftOpen = true;
		this.panels.leftTab = 'assets';
		this.openMediaId = mediaId;
	}

	#findInsertionSpot(screen: Point): InsertionSpot {
		const { editor } = this;
		return findFigureSpot(editor, editor.toDesign(screen)) ?? editor.scope;
	}

	insertMedia(media: LibraryMedia, screen: Point = this.editor.viewport.center()) {
		if (this.placeMedia) {
			this.placeMedia(media);
			return;
		}
		const { editor } = this;
		const id = insertFigure(editor, media, this.#findInsertionSpot(screen), generateUuidV7);
		if (id === undefined) return;
		editor.selection.replace([id]);
		void this.restoreLostFocus();
		void tick().then(() => requestAnimationFrame(() => revealNodes(editor, [id])));
	}

	dropMedia(mediaId: AssetId, screen: Point) {
		const entry = this.media.store.find(mediaId);
		if (entry?.kind !== 'available' || entry.media.status !== 'ready') return;
		this.editor.leaveScopeAt(screen);
		this.insertMedia(entry.media, screen);
	}

	dropFiles(files: Iterable<File>, screen: Point) {
		this.editor.leaveScopeAt(screen);
		this.canvasUploads.add(files, this.#findInsertionSpot(screen));
	}

	#insertUploaded(media: LibraryMedia, spot: InsertionSpot) {
		const { editor, interaction } = this;
		const refused = this.finished || this.publishing;
		this.uploadNotice = refused ? m.studio_session_upload_after_publishing() : undefined;
		if (refused) return;
		const id = insertFigure(editor, media, spot, generateUuidV7);
		const idle = editor.selection.ids.length === 0 && !editor.textEdit && !interaction.gesturing;
		if (id !== undefined && idle) editor.selection.replace([id]);
	}

	renameTitle(text: string) {
		const id = this.titleHeadingId;
		const title = text.trim();
		if (id === undefined || title === '' || !this.title.editable || title === this.title.text) {
			return;
		}
		this.editor.store.commit({
			label: m.studio_history_rename_document(),
			operations: [setNodeField(id, 'content', [{ type: 'text', text: title }])]
		});
	}

	startEditing(id: NodeId, point?: Point) {
		const type = this.document.nodes[id]?.type;
		if (type === 'chart') this.openChartData(id);
		else if (type === 'formula') void this.#editFormula(id);
		else if (type === 'table') this.startTableEdit(id, point);
		else if (type === 'facts') void this.#editFacts(id);
		else this.startTextEdit(id, point);
	}

	async #editFormula(id: NodeId) {
		if (this.editor.readerPreview || !this.editor.can(id, 'editText')) return;
		this.setTool('select');
		this.showContent(id);
		await tick();
		document.querySelector<HTMLElement>('[data-formula-source]')?.focus();
	}

	async #editFacts(id: NodeId) {
		if (this.editor.readerPreview || !this.editor.can(id, 'editText')) return;
		const [first] = readFactEntries(this.document.nodes[id]);
		if (first) {
			this.startFactEdit(id, first.id, 'label');
			return;
		}
		this.setTool('select');
		this.showContent(id);
		await tick();
		document.querySelector<HTMLElement>('[data-add-fact-entry]')?.focus();
	}

	startFactEdit(id: NodeId, elementId: string, part: FactPart) {
		const { editor } = this;
		if (editor.readerPreview || !editor.can(id, 'editText')) return;
		this.finishTableEdit();
		this.setTool('select');
		editor.selection.replace([id]);
		this.textNotice = undefined;
		this.panels.inspectorOpen = true;
		this.panels.inspectorTab = 'content';
		editor.textEdit = { id, point: undefined, elementId, part };
	}

	showContent(id: NodeId) {
		this.finishTextEdit();
		this.editor.selection.replace([id]);
		this.panels.inspectorOpen = true;
		this.panels.inspectorTab = 'content';
	}

	openChartData(id: NodeId) {
		if (this.editor.readerPreview) return;
		this.setTool('select');
		this.showContent(id);
		this.chartDataId = id;
	}

	startTextEdit(id: NodeId, point?: Point) {
		const { editor } = this;
		if (editor.readerPreview || !editor.can(id, 'editText')) return;
		this.finishTableEdit();
		this.setTool('select');
		editor.selection.replace([id]);
		this.textNotice = undefined;
		if (hasCaptionField(editor.document.nodes[id])) {
			this.panels.inspectorOpen = true;
			this.panels.inspectorTab = 'content';
		}
		editor.textEdit = { id, point };
	}

	startCrop(id: NodeId) {
		const { editor, crop } = this;
		if (editor.readerPreview || !crop.canStart(id)) return;
		this.finishTextEdit();
		this.setTool('select');
		editor.selection.replace([id]);
		crop.start(id);
	}

	get activeTextEditor(): TextEditor | undefined {
		return this.editor.textEdit ? this.#textEditor : undefined;
	}

	attachTextEditor(textEditor: TextEditor | undefined) {
		this.#textEditor = textEditor;
	}

	finishTextEdit() {
		const { editor } = this;
		const request = editor.textEdit;
		const textEditor = this.#textEditor;
		if (!request) return;
		editor.textEdit = undefined;
		this.#textEditor = undefined;
		const result = textEditor?.read();
		this.textNotice = result?.kind === 'invalid' ? result.reason : undefined;
		if (result?.kind !== 'changed') return;
		const operation = describeTextChange(editor.store.committedDocument, request, result);
		if (!operation) return;
		editor.store.commit({ label: TEXT_EDIT_LABELS[result.field], operations: [operation] });
	}

	startTableEdit(id: NodeId, point?: Point) {
		const { editor } = this;
		if (editor.readerPreview || !editor.can(id, 'editText')) return;
		this.finishTableEdit();
		this.setTool('select');
		editor.selection.replace([id]);
		this.tableEditor = createSessionTableEditor(this, id, point);
	}

	finishTableEdit() {
		this.finishTextEdit();
		this.tableEditor = undefined;
	}

	openContextMenu(request: ContextMenuRequest) {
		this.contextMenu = request;
	}

	closeContextMenu() {
		this.contextMenu = undefined;
	}
}

export const [getStudioSession, setStudioSession] = createContext<StudioSession>();
