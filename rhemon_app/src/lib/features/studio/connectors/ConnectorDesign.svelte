<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { CONNECTOR_SIDES } from '#lib/features/documents/connector-geometry.ts';
	import {
		CONNECTOR_MARKERS,
		MAX_CONNECTOR_WIDTH,
		resolveConnector,
		type ResolvedConnector
	} from '#lib/features/documents/connectors.ts';
	import type {
		ConnectorMarker,
		ConnectorSide,
		ConnectorStroke,
		LineStyle,
		NodeId
	} from '#lib/features/documents/types.ts';
	import PaintSection from '../inspector/PaintSection.svelte';
	import ActionButton from '../ui/ActionButton.svelte';
	import NumberField from '../ui/NumberField.svelte';
	import PanelSection from '../ui/PanelSection.svelte';
	import Segmented from '../ui/Segmented.svelte';
	import SelectField from '../ui/SelectField.svelte';
	import {
		changeMarker,
		changeRoute,
		changeSide,
		changeStrokes,
		DEFAULT_CONNECTOR_STROKE,
		swapDirection,
		type ConnectorEndName,
		type ConnectorMarkerField,
		type ConnectorStore
	} from './connector-actions.ts';

	interface Props {
		ids: readonly NodeId[];
		store: ConnectorStore;
	}

	interface Option {
		value: string;
		label: string;
	}

	type Route = ResolvedConnector['route'];
	type Dash = LineStyle | 'solid';

	const MIN_WIDTH = 0.5;
	const MIXED = 'mixed';
	const UNSET = 'unset';

	const ROUTES: readonly { value: Route; label: string }[] = [
		{ value: 'straight', label: m.studio_connector_route_straight() },
		{ value: 'elbow', label: m.studio_connector_route_elbow() },
		{ value: 'curve', label: m.studio_connector_route_curve() }
	];
	const DASHES: readonly { value: Dash; label: string }[] = [
		{ value: 'solid', label: m.studio_connector_line_solid() },
		{ value: 'dashed', label: m.studio_connector_line_dashed() },
		{ value: 'dotted', label: m.studio_connector_line_dotted() }
	];
	const MARKER_LABELS: Readonly<Record<ConnectorMarker, string>> = {
		arrow: m.studio_connector_marker_arrow(),
		triangle: m.studio_connector_marker_triangle(),
		circle: m.studio_connector_marker_circle(),
		diamond: m.studio_connector_marker_diamond(),
		bar: m.studio_connector_marker_bar()
	};
	const SIDE_LABELS: Readonly<Record<ConnectorSide, string>> = {
		top: m.studio_connector_side_top(),
		right: m.studio_connector_side_right(),
		bottom: m.studio_connector_side_bottom(),
		left: m.studio_connector_side_left()
	};
	const MARKER_OPTIONS: readonly Option[] = [
		{ value: UNSET, label: m.studio_connector_marker_none() },
		...CONNECTOR_MARKERS.map((value) => ({ value, label: MARKER_LABELS[value] }))
	];
	const SIDE_OPTIONS: readonly Option[] = [
		{ value: UNSET, label: m.studio_connector_side_automatic() },
		...CONNECTOR_SIDES.map((value) => ({ value, label: SIDE_LABELS[value] }))
	];
	const MARKER_FIELDS: readonly { field: ConnectorMarkerField; label: string }[] = [
		{ field: 'start', label: m.studio_connector_start() },
		{ field: 'end', label: m.studio_connector_end() }
	];
	const SIDE_FIELDS: readonly { end: ConnectorEndName; label: string }[] = [
		{ end: 'from', label: m.studio_connector_from_side() },
		{ end: 'to', label: m.studio_connector_to_side() }
	];

	let { ids, store }: Props = $props();

	const connectors = $derived(
		ids.map((id) => [id, resolveConnector(store.document.nodes[id])] as const)
	);
	const colors = $derived(
		new Map(connectors.map(([id, connector]) => [id, connector?.stroke.color]))
	);
	const width = $derived(readShared((connector) => connector?.stroke.width));
	const route = $derived(readShared((connector) => connector?.route));
	const dash = $derived(readShared((connector): Dash => connector?.stroke.line ?? 'solid'));

	function readShared<Value>(
		read: (connector: ResolvedConnector | undefined) => Value
	): Value | undefined {
		const values = connectors.map(([, connector]) => read(connector));
		return values.every((value) => value === values[0]) ? values[0] : undefined;
	}

	function selectShared(
		options: readonly Option[],
		read: (connector: ResolvedConnector | undefined) => string | undefined
	): { value: string; options: readonly Option[] } {
		const value = readShared((connector) => read(connector) ?? UNSET);
		if (value !== undefined) return { value, options };
		return { value: MIXED, options: [{ value: MIXED, label: m.studio_color_mixed() }, ...options] };
	}

	function buildStrokes(change: (id: NodeId) => Partial<ConnectorStroke>) {
		return changeStrokes(store.document, new Map(ids.map((id) => [id, change(id)])));
	}

	function buildColors(next: ReadonlyMap<NodeId, string | undefined>) {
		return buildStrokes((id) => ({ color: next.get(id) ?? DEFAULT_CONNECTOR_STROKE.color }));
	}

	function setMarker(field: ConnectorMarkerField, value: string) {
		if (value === MIXED) return;
		const marker = CONNECTOR_MARKERS.find((candidate) => candidate === value);
		store.commit(changeMarker(store.document, ids, field, marker));
	}

	function setSide(end: ConnectorEndName, value: string) {
		if (value === MIXED) return;
		const side = CONNECTOR_SIDES.find((candidate) => candidate === value);
		store.commit(changeSide(store.document, ids, end, side));
	}
</script>

<PanelSection title={m.studio_element_connector()}>
	<Segmented
		label={m.studio_connector_route()}
		options={ROUTES}
		value={route}
		onchange={(value: Route) =>
			store.commit(changeRoute(store.document, ids, value === 'straight' ? undefined : value))}
	/>
	<div class="pair">
		{#each MARKER_FIELDS as { field, label } (field)}
			{@const shared = selectShared(MARKER_OPTIONS, (connector) => connector?.[field])}
			<SelectField
				{label}
				options={shared.options}
				value={shared.value}
				onchange={(value: string) => setMarker(field, value)}
			/>
		{/each}
		{#each SIDE_FIELDS as { end, label } (end)}
			{@const shared = selectShared(SIDE_OPTIONS, (connector) => connector?.[end].side)}
			<SelectField
				{label}
				options={shared.options}
				value={shared.value}
				onchange={(value: string) => setSide(end, value)}
			/>
		{/each}
	</div>
	<ActionButton onclick={() => store.commit(swapDirection(store.document, ids))}>
		{m.studio_history_swap_connector()}
	</ActionButton>
</PanelSection>

<PaintSection
	title={m.studio_planned_stroke_title()}
	paints={colors}
	onpreview={(next: Map<NodeId, string>) => store.preview(buildColors(next))}
	oncancel={() => store.cancelPreview()}
	oncommit={(next: Map<NodeId, string | undefined>) => store.commit(buildColors(next))}
>
	<div class="stroke">
		<NumberField
			label={m.studio_stroke_width()}
			prefix="W"
			value={width}
			mixed={width === undefined}
			unit="px"
			precision={1}
			min={MIN_WIDTH}
			max={MAX_CONNECTOR_WIDTH}
			oncommit={(value: number) =>
				store.commit(
					buildStrokes(() => ({ width: value })),
					{ coalesceKey: `connector-width-${ids.join(',')}` }
				)}
		/>
		<Segmented
			label={m.studio_connector_line()}
			options={DASHES}
			value={dash}
			onchange={(value: Dash) =>
				store.commit(buildStrokes(() => ({ line: value === 'solid' ? undefined : value })))}
		/>
	</div>
</PaintSection>

<style>
	.pair {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: var(--studio-gap-4);
	}

	.stroke {
		display: grid;
		gap: var(--studio-gap-4);
	}
</style>
