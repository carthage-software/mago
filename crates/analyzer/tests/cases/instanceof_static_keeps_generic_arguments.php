<?php

declare(strict_types=1);

/**
 * @template T
 */
abstract class InstanceofStaticBox
{
    /**
     * @var T
     */
    public mixed $value;

    /**
     * @param InstanceofStaticBox<int> $other
     */
    public function isSameKind(InstanceofStaticBox $other): bool
    {
        if ($other instanceof static) {
            // @mago-expect analysis:redundant-condition-given-docblock-type
            return $other instanceof static ? true : false;
        }

        return false;
    }
}
