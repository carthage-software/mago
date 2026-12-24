<?php

declare(strict_types=1);

/**
 * @throws DivisionByZeroError
 * @throws ArithmeticError
 */
function intdiv_by_zero_named_divisor(int $value): void
{
    // @mago-expect analysis:invalid-operand
    intdiv(num1: $value, num2: 0);
}
