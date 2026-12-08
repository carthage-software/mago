<?php

declare(strict_types=1);

/** @return non-empty-mixed */
function null_value(): mixed
{
    // @mago-expect analysis:invalid-return-statement
    return null;
}

/** @return non-empty-mixed */
function false_value(): mixed
{
    // @mago-expect analysis:invalid-return-statement
    return false;
}

/** @return non-empty-mixed */
function truthy_value(): mixed
{
    return 'x';
}

/**
 * @param non-empty-mixed $value
 *
 * @return non-empty-mixed
 */
function passed_on(mixed $value): mixed
{
    return $value;
}
