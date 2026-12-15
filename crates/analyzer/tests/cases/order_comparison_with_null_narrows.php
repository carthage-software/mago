<?php

declare(strict_types=1);

/** @param non-empty-string $s */
function null_order_takes_non_empty(string $s): void
{
    echo $s;
}

/** @param int|non-empty-string $v */
function null_order_takes_int_or_non_empty(int|string $v): void
{
    echo $v;
}

function null_order_greater(null|string $s): void
{
    // @mago-expect analysis:possibly-null-operand,null-operand
    if ($s > null) {
        null_order_takes_non_empty($s);
    }
}

function null_order_less_or_equal(int|string|null $v): void
{
    // @mago-expect analysis:possibly-null-operand,null-operand
    if ($v <= null) {
        echo 'small';
    } else {
        null_order_takes_int_or_non_empty($v);
    }
}

function null_order_null_on_the_left(null|string $s): void
{
    // @mago-expect analysis:null-operand,possibly-null-operand
    if (null < $s) {
        null_order_takes_non_empty($s);
    }
}
