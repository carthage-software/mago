<?php

declare(strict_types=1);

/**
 * @param literal-string $value
 */
function many_literals_take_literal(string $value): void
{
    echo $value;
}

/**
 * @param '1'|'2'|'3'|'4'|'5'|'6'|'7'|'8'|'9'|'10'|'11'|'12' $left
 * @param '1'|'2'|'3'|'4'|'5'|'6'|'7'|'8'|'9'|'10'|'11'|'12' $right
 */
function many_literals_concatenated(string $left, string $right, string $other): void
{
    many_literals_take_literal($left . $right);
    many_literals_take_literal("{$left}{$right}");
    // @mago-expect analysis:possibly-invalid-argument
    many_literals_take_literal($left . $other);
}
