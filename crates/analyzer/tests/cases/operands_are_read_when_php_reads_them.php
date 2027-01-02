<?php

declare(strict_types=1);

final class OperandOrderCounter
{
    private int $count = 0;
    private string $log = '';

    private function bump(): int
    {
        $this->count = 10;

        return 1;
    }

    private function write(): string
    {
        $this->log .= 'b';

        return 'c';
    }

    /** @return 1 */
    public function compound(): int
    {
        $this->count = 0;
        $this->count += $this->bump();

        return $this->count; // @mago-expect analysis:invalid-return-statement
    }

    /** @return 'ac' */
    public function compoundConcat(): string
    {
        $this->log = 'a';
        $this->log .= $this->write();

        return $this->log; // @mago-expect analysis:invalid-return-statement
    }
}

/** @return 1 */
function operand_order_addition(): int
{
    $i = 0;

    return $i + $i++;
}

/** @return 1 */
function operand_order_parenthesized(): int
{
    $i = 0;

    return ($i) + $i++;
}

/** @return 0 */
function operand_order_computed_left_runs_first(): int
{
    $i = 0;

    return ($i + 0) + $i++;
}

/** @return 6 */
function operand_order_assignment(): int
{
    $i = 1;

    return $i + ($i = 3);
}

/** @return '1011' */
function operand_order_concat(): string
{
    $i = 0;

    return $i . $i++ . $i . $i++;
}

/** @return false */
function operand_order_identical(): bool
{
    $i = 0;

    return $i === $i++; // @mago-expect analysis:redundant-comparison
}

/** @return true */
function operand_order_greater(): bool
{
    $i = 0;

    return $i > $i++; // @mago-expect analysis:redundant-comparison
}

/** @return 1 */
function operand_order_spaceship(): int
{
    $i = 0;

    return $i <=> $i++; // @mago-expect analysis:redundant-type-comparison
}

/** @return true */
function operand_order_xor(): bool
{
    $i = 0;

    return $i xor $i++; // @mago-expect analysis:redundant-logical-operation
}

/** @return 3 */
function operand_order_compound(): int
{
    $i = 1;
    $i += $i++;

    return $i;
}

/** @return 'abab' */
function operand_order_nested_compound(): string
{
    $s = 'a';
    $s .= $s .= 'b';

    return $s;
}

/** @return '212' */
function operand_order_compound_concat(): string
{
    $i = '1';
    $i .= $i++ . $i;

    return $i;
}

/** @return array{1: 0} */
function operand_order_variable_offset_of_a_target(): array
{
    $i = 0;
    $a = [];
    $a[$i] = $i++;

    return $a;
}

/** @return array{0: 0} */
function operand_order_computed_offset_of_a_target(): array
{
    $i = 0;
    $a = [];
    $a[$i + 0] = $i++;

    return $a;
}

/** @return list{5, 6} */
function operand_order_compound_offset(): array
{
    $i = 0;
    $a = [5, 6];
    $a[$i] += $i++;

    return $a;
}

/** @return list{6, 6} */
function operand_order_compound_offset_with_effects(): array
{
    $i = 0;
    $a = [5, 6];
    $a[$i++] += $i;

    return $a;
}
