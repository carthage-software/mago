<?php

declare(strict_types=1);

/**
 * @template T
 */
abstract class VendorTagBase
{
    /**
     * @return T
     */
    abstract public function fromClass(): mixed;
}

/**
 * @template T
 */
interface VendorTagContract
{
    /**
     * @return T
     */
    public function fromInterface(): mixed;
}

/**
 * @template T
 */
trait VendorTagHelper
{
    /**
     * @return T
     */
    abstract public function fromTrait(): mixed;
}

/**
 * @psalm-extends VendorTagBase<int>
 * @phpstan-extends VendorTagBase<string>
 * @psalm-implements VendorTagContract<int>
 * @phpstan-implements VendorTagContract<string>
 */
abstract class VendorTagChild extends VendorTagBase implements VendorTagContract
{
    /**
     * @psalm-use VendorTagHelper<int>
     * @phpstan-use VendorTagHelper<string>
     */
    use VendorTagHelper;
}

function psalm_inheritance_tags_win_over_phpstan(VendorTagChild $child): int
{
    return $child->fromClass() + $child->fromInterface() + $child->fromTrait();
}
