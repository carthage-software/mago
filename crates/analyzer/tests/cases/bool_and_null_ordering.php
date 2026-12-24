<?php

declare(strict_types=1);

function positive(float $ratio): bool
{
    return true > $ratio;
}

function null_below_zero(): bool
{
    $zero = 0.0;

    // @mago-expect analysis:null-operand
    return null < $zero;
}

/**
 * @return true
 */
function null_below_text(): bool
{
    // @mago-expect analysis:redundant-comparison,null-operand
    return null < 'a';
}

/**
 * @return true
 */
function false_below_one(): bool
{
    // @mago-expect analysis:redundant-comparison,false-operand
    return false < 1;
}
