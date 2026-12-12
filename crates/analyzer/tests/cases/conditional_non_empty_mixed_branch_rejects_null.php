<?php

declare(strict_types=1);

/**
 * @param string|null $key
 *
 * @return ($key is null ? int : non-empty-mixed)
 */
function conditional_non_empty_mixed_branch(?string $key = null): mixed
{
    if ($key === 'none') {
        // @mago-expect analysis:invalid-return-statement
        return null;
    }

    return 1;
}

/**
 * @param string|null $key
 *
 * @return ($key is null ? int : mixed)
 */
function conditional_mixed_branch(?string $key = null): mixed
{
    if ($key === 'none') {
        return null;
    }

    return 1;
}
