<?php

declare(strict_types=1);

/**
 * @param-out ?int $value
 */
function write_forgets_clauses_set(?int &$value, int $input): void
{
    $value = $input > 0 ? $input : null;
}

/**
 * @param array{k: ?int} $values
 */
function by_reference_item_write_forgets_clauses(array $values, bool $flag): void
{
    if ($flag && $values['k'] === null) {
        return;
    }

    write_forgets_clauses_set($values['k'], 0);

    if ($flag && $values['k'] === null) {
        echo 'null';
    }
}

final class WriteForgetsClausesStatic
{
    public static ?int $value = null;
}

function static_property_write_forgets_clauses(bool $flag): void
{
    if ($flag && WriteForgetsClausesStatic::$value === null) {
        return;
    }

    WriteForgetsClausesStatic::$value = null;

    // @mago-expect analysis:redundant-comparison,redundant-logical-operation
    if ($flag && WriteForgetsClausesStatic::$value === null) {
        echo 'null';
    }
}
