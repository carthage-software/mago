<?php

declare(strict_types=1);

/**
 * @return list<non-falsy-string>
 */
function method_names(object $object): array
{
    return get_class_methods($object);
}
