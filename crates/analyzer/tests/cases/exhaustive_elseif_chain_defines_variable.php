<?php

declare(strict_types=1);

function exhaustive_bool_chain(bool $flag): int
{
    if ($flag === true) {
        $value = 1;
    // @mago-expect analysis:redundant-comparison,redundant-condition
    } elseif ($flag === false) {
        $value = 2;
    }

    return $value;
}

/**
 * @return 1|2
 */
function exhaustive_int_chain(int $number): int
{
    $value = 0;
    if ($number > 0) {
        $value = 1;
    // @mago-expect analysis:redundant-comparison,redundant-condition,redundant-condition
    } elseif ($number <= 0) {
        $value = 2;
    }

    return $value;
}
