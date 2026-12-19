<?php

declare(strict_types=1);

/**
 * @throws DivisionByZeroError
 * @throws ArithmeticError
 */
function intdiv_by_zero_does_not_continue(int $value): int
{
    if ($value === 0) {
        // @mago-expect analysis:invalid-operand
        intdiv(1, $value);
    } else {
        $result = intdiv(10, $value);
    }

    return $result;
}
