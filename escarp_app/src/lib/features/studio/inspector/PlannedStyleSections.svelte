<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ArrowDown from '@lucide/svelte/icons/arrow-down';
	import ArrowRight from '@lucide/svelte/icons/arrow-right';
	import Grid2x2 from '@lucide/svelte/icons/grid-2x2';
	import SquareRoundCorner from '@lucide/svelte/icons/square-round-corner';
	import FieldRow from '../ui/FieldRow.svelte';
	import NumberField from '../ui/NumberField.svelte';
	import PanelSection from '../ui/PanelSection.svelte';
	import Segmented from '../ui/Segmented.svelte';
	import SelectField from '../ui/SelectField.svelte';

	interface Props {
		textBearing: boolean;
	}

	let { textBearing }: Props = $props();

	const STYLE_REASON = 'Arrives with typed node styles.';
	const GROUP_REASON = 'Arrives with layout groups.';
	const NO_OPTIONS: readonly { value: string; label: string }[] = [];
	const DIRECTIONS = [
		{ value: 'row', label: 'Row', icon: ArrowRight },
		{ value: 'column', label: 'Column', icon: ArrowDown },
		{ value: 'grid', label: 'Grid', icon: Grid2x2 }
	] as const;
</script>

{#if textBearing}
	<PanelSection
		title="Typography"
		open={false}
		note="Text uses the article typography. Fonts, sizes and spacing per element arrive with typed node styles and design tokens."
	>
		<SelectField
			label="Font"
			options={NO_OPTIONS}
			value={undefined}
			placeholder="Article font"
			disabled
			reason={STYLE_REASON}
		/>
		<div class="pair">
			<NumberField
				label="Font size"
				prefix="Aa"
				value={undefined}
				unit="px"
				disabled
				reason={STYLE_REASON}
			/>
			<NumberField
				label="Line height"
				prefix="LH"
				value={undefined}
				disabled
				reason={STYLE_REASON}
			/>
		</div>
	</PanelSection>
{/if}

<PanelSection
	title="Stroke and effects"
	open={false}
	note="Strokes, corner radius, opacity and shadows arrive with typed node styles."
>
	<div class="pair">
		<NumberField
			label="Stroke width"
			prefix="S"
			value={undefined}
			unit="px"
			disabled
			reason={STYLE_REASON}
		/>
		<NumberField
			label="Corner radius"
			icon={SquareRoundCorner}
			value={undefined}
			unit="px"
			disabled
			reason={STYLE_REASON}
		/>
	</div>
</PanelSection>

<PanelSection
	title="Spacing"
	open={false}
	note="Padding and margins arrive with typed node styles."
>
	<FieldRow label="Padding" columns={2}>
		<NumberField
			label="Horizontal padding"
			prefix="H"
			value={undefined}
			disabled
			reason={STYLE_REASON}
		/>
		<NumberField
			label="Vertical padding"
			prefix="V"
			value={undefined}
			disabled
			reason={STYLE_REASON}
		/>
	</FieldRow>
</PanelSection>

<PanelSection
	title="Auto layout"
	open={false}
	note="Rows, columns and grids with gaps arrive with layout groups. Schema 1 places elements freely or in reading flow."
>
	<Segmented
		label="Direction"
		options={DIRECTIONS}
		value={undefined}
		disabled
		reason={GROUP_REASON}
	/>
	<div class="pair">
		<NumberField label="Gap" prefix="G" value={undefined} disabled reason={GROUP_REASON} />
		<NumberField label="Padding" prefix="P" value={undefined} disabled reason={GROUP_REASON} />
	</div>
</PanelSection>

<style>
	.pair {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: var(--studio-gap-3);
	}
</style>
