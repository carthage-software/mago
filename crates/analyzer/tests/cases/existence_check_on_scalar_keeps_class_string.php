<?php

declare(strict_types=1);

/** @param array-key $handler */
function existence_check_on_array_key($handler): string
{
    // @mago-expect analysis:less-specific-argument
    if (method_exists($handler, 'boot')) {
        return $handler;
    }

    return '';
}

/** @param scalar $handler */
function existence_check_on_scalar($handler): string
{
    // @mago-expect analysis:possibly-invalid-argument
    if (method_exists($handler, 'boot')) {
        return $handler;
    }

    return '';
}

/** @param array-key $handler */
function property_check_on_array_key($handler): string
{
    // @mago-expect analysis:possibly-invalid-argument
    if (property_exists($handler, 'name')) {
        return $handler;
    }

    return '';
}
