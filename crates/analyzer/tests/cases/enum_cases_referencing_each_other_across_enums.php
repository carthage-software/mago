<?php

declare(strict_types=1);

enum EnumCrossReferenceA: string
{
    // @mago-expect analysis:invalid-enum-case-value,self-referencing-constant
    case A = EnumCrossReferenceB::B->value;
}

enum EnumCrossReferenceB: string
{
    // @mago-expect analysis:invalid-enum-case-value,self-referencing-constant
    case B = EnumCrossReferenceA::A->value;
}
