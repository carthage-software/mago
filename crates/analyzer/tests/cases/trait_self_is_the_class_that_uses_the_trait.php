<?php

declare(strict_types=1);

interface TraitSelfParameterContract
{
    public function accept(TraitSelfParameterParent $value): void;
}

trait TraitSelfParameter
{
    public function accept(self $value): void
    {
        echo $value::class;
    }
}

class TraitSelfParameterParent
{
    use TraitSelfParameter;
}

class TraitSelfParameterChild extends TraitSelfParameterParent implements TraitSelfParameterContract {}

interface TraitSelfReturnContract
{
    public function make(): TraitSelfReturnChild;
}

trait TraitSelfReturn
{
    // @mago-expect analysis:incompatible-return-type
    public function make(): self
    {
        return $this;
    }
}

class TraitSelfReturnParent
{
    use TraitSelfReturn;
}

class TraitSelfReturnChild extends TraitSelfReturnParent implements TraitSelfReturnContract {}
