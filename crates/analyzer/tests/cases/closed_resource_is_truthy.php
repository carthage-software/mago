<?php

declare(strict_types=1);

/**
 * @param closed-resource $resource
 *
 * @return 'truthy'
 */
function closed_resource_is_truthy($resource): string
{
    // @mago-expect analysis:docblock-type-contradiction
    if (!$resource) {
        return 'truthy';
    }

    return 'truthy';
}

/**
 * @param closed-resource|null $resource
 *
 * @return closed-resource
 *
 * @throws InvalidArgumentException
 */
function closed_resource_survives_truthy_check($resource)
{
    if (!$resource) {
        throw new InvalidArgumentException('Missing resource.');
    }

    return $resource;
}
