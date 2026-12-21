<?php

declare(strict_types=1);

interface EnumCaseShadowedConstant
{
    public const SHADOWED = 1;
}

enum EnumCaseShadowsConstant implements EnumCaseShadowedConstant
{
    case SHADOWED;
    case OTHER;
}

function enum_case_shadows_take_case(EnumCaseShadowsConstant $_case): void
{
}

/**
 * @param EnumCaseShadowsConstant::SHADOWED $case
 */
function enum_case_shadows_interface_constant(EnumCaseShadowsConstant $case): void
{
    enum_case_shadows_take_case(EnumCaseShadowsConstant::SHADOWED);
    enum_case_shadows_take_case($case);
}
