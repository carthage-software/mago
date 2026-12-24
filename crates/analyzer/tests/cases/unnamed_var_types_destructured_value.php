<?php

declare(strict_types=1);

/**
 * @return array<mixed>
 */
function unnamed_var_destructured_source(): array
{
    return [];
}

function unnamed_var_types_destructured_value(): string
{
    /** @var array{int, array{string, bool}} */
    [$number, [$text, $flag]] = unnamed_var_destructured_source();

    return $flag ? $text . $number : '';
}
