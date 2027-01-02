<?php

declare(strict_types=1);

final class DynamicPropertyRecord
{
    public int|string $p0 = 0;
    public int|string $p1 = 0;
    public static int|string $s0 = 0;
}

/** @param-out 'written' $value */
function dynamic_property_write(mixed &$value): void
{
    $value = 'written';
}

/** @return array{1, 5} */
function dynamic_property_assignment(DynamicPropertyRecord $record): array
{
    $i = 0;
    $record->p0 = 1;
    $record->{'p' . $i++} = 5;

    return [$i, $record->p0];
}

/** @return 5 */
function dynamic_property_variable_name(DynamicPropertyRecord $record): int|string
{
    $name = 'p0';
    $record->p0 = 1;
    $record->$name = 5;

    return $record->p0;
}

/** @return array{1, 'written'} */
function dynamic_property_by_reference_argument(DynamicPropertyRecord $record): array
{
    $i = 0;
    $record->p0 = 1;
    dynamic_property_write($record->{'p' . $i++});

    return [$i, $record->p0];
}

/** @param array<string, string> $row */
function dynamic_property_unknown_name(DynamicPropertyRecord $record, array $row): string
{
    $record->p0 = 1;
    foreach ($row as $name => $value) {
        $record->$name = $value; // @mago-expect analysis:string-member-selector
    }

    return $record->p0 === 1 ? 'same' : 'changed';
}

function dynamic_static_property(): string
{
    $name = 's0';
    DynamicPropertyRecord::$s0 = 1;
    DynamicPropertyRecord::$$name = 5;

    return DynamicPropertyRecord::$s0 === 1 ? 'same' : 'changed';
}

/** @return 1 */
function dynamic_static_property_name_runs_once(): int
{
    $i = 0;
    DynamicPropertyRecord::${'s' . $i++} .= 'x';

    return $i;
}
