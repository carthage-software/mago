<?php

declare(strict_types=1);

trait RequiredTraitInner
{
    public function inner(): int
    {
        return 1;
    }
}

/**
 * @require-extends RequiredTraitFactory
 */
trait RequiredTraitStates
{
    use RequiredTraitInner;
}

class RequiredTraitFactory
{
    use RequiredTraitStates;
}

function required_trait_inner(): int
{
    return (new RequiredTraitFactory())->inner();
}
