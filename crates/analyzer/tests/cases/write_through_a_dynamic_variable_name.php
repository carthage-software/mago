<?php

declare(strict_types=1);

/** @param-out 'written' $value */
function dynamic_name_write(mixed &$value): void
{
    $value = 'written';
}

/** @return array{1, 'written', 2} */
function dynamic_name_by_reference_argument(): array
{
    $i = 0;
    $v0 = 1;
    $v1 = 2;
    dynamic_name_write(${'v' . $i++});

    return [$i, $v0, $v1];
}

/** @return array{1, 5, 2} */
function dynamic_name_assignment(): array
{
    $i = 0;
    $v0 = 1;
    $v1 = 2;
    ${'v' . $i++} = 5;

    return [$i, $v0, $v1];
}

/** @return 5 */
function dynamic_name_nested_variable(): int
{
    $name = 'value';
    $value = 1;
    $$name = 5;

    return $value;
}

/** @return 5 */
function dynamic_name_defines_the_variable(): int
{
    $name = 'value';
    $$name = 5;

    return $value;
}

/** @return array{1, '1x'} */
function dynamic_name_compound(): array
{
    $i = 0;
    $v0 = 1;
    ${'v' . $i++} .= 'x';

    return [$i, $v0];
}

/** @return array{1, 2} */
function dynamic_name_increment(): array
{
    $i = 0;
    $v0 = 1;
    ${'v' . $i++}++;

    return [$i, $v0];
}

/** @return array{2, 8, 9} */
function dynamic_name_destructuring(): array
{
    $i = 0;
    [${'v' . $i++}, ${'v' . $i++}] = [8, 9];

    return [$i, $v0, $v1];
}

/** @return array{1, 7} */
function dynamic_name_foreach(): array
{
    $i = 0;
    $v0 = 1;
    foreach ([7] as ${'v' . $i++}) {
    }

    return [$i, $v0];
}

/** @return array{1, list{1, 5}, list{5}} */
function dynamic_name_offset(): array
{
    $i = 0;
    $v0 = [1];
    ${'v' . $i++}[] = 5;
    $name = 'w';
    $w = [1];
    $$name[0] = 5;

    return [$i, $v0, $w];
}

/** @return 1.5 */
function dynamic_name_reference(): float
{
    $name = 'value';
    $value = 1;
    $reference = &$$name;
    $reference = 1.5;

    return $value;
}

function dynamic_name_in_a_loop(): int
{
    $name = 'value';
    $value = 0;
    while (rand(0, 1) === 1) {
        $$name = $value + 1;
    }

    return $value === 2 ? 3 : 4;
}
