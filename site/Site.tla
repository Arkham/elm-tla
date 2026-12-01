---- MODULE Site ----
\* Interactive state machine for the elm-tla website:
\* - Hero tangram cycles strictly clockwise: Elm -> Cat -> Heart -> Fish -> Elm.
\* - Trying a non-adjacent shape keeps the current shape and records the denied target.
\* - Quick Start setup tabs switch independently between Npm and Nix.
VARIABLES shape, denied, setupTab

Shapes == {"Elm", "Cat", "Heart", "Fish"}
Tabs == {"Npm", "Nix"}

NextShape(s) ==
    CASE s = "Elm"   -> "Cat"
      [] s = "Cat"   -> "Heart"
      [] s = "Heart" -> "Fish"
      [] OTHER       -> "Elm"

TryShapeValue(s, t) ==
    IF t = NextShape(s) THEN t ELSE s

TryDeniedValue(s, d, t) ==
    IF t = NextShape(s) THEN <<"Nothing">>
    ELSE IF t = s THEN d
    ELSE <<"Just", t>>

Init ==
    /\ shape = "Elm"
    /\ denied = <<"Nothing">>
    /\ setupTab = "Npm"

StepShape ==
    /\ shape' = NextShape(shape)
    /\ denied' = <<"Nothing">>
    /\ UNCHANGED setupTab

TryElm ==
    /\ shape' = TryShapeValue(shape, "Elm")
    /\ denied' = TryDeniedValue(shape, denied, "Elm")
    /\ UNCHANGED setupTab

TryCat ==
    /\ shape' = TryShapeValue(shape, "Cat")
    /\ denied' = TryDeniedValue(shape, denied, "Cat")
    /\ UNCHANGED setupTab

TryHeart ==
    /\ shape' = TryShapeValue(shape, "Heart")
    /\ denied' = TryDeniedValue(shape, denied, "Heart")
    /\ UNCHANGED setupTab

TryFish ==
    /\ shape' = TryShapeValue(shape, "Fish")
    /\ denied' = TryDeniedValue(shape, denied, "Fish")
    /\ UNCHANGED setupTab

ClearDenied ==
    /\ denied # <<"Nothing">>
    /\ denied' = <<"Nothing">>
    /\ UNCHANGED <<shape, setupTab>>

ChooseNpm ==
    /\ setupTab' = "Npm"
    /\ UNCHANGED <<shape, denied>>

ChooseNix ==
    /\ setupTab' = "Nix"
    /\ UNCHANGED <<shape, denied>>

Next ==
    \/ StepShape
    \/ TryElm
    \/ TryCat
    \/ TryHeart
    \/ TryFish
    \/ ClearDenied
    \/ ChooseNpm
    \/ ChooseNix

TypeOK ==
    /\ shape \in Shapes
    /\ setupTab \in Tabs
    /\ denied \in ({<<"Nothing">>} \cup ({"Just"} \X Shapes))
    /\ \A s \in Shapes : denied = <<"Just", s>> => (s # shape /\ s # NextShape(shape))
====
