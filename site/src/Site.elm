port module Site exposing (main)

import Browser
import Browser.Dom
import Highlight exposing (Language(..))
import Html exposing (Html, a, article, button, code, div, em, footer, h1, h2, h3, header, main_, nav, p, pre, section, span, strong, table, tbody, td, text, th, thead, tr)
import Html.Attributes exposing (attribute, class, hidden, href, id, tabindex, type_)
import Html.Events exposing (onClick, preventDefaultOn)
import Html.Lazy exposing (lazy, lazy2, lazy5)
import Json.Decode as Decode
import Mochi
import Process
import SiteState exposing (SetupTab(..), Shape(..))
import Snippets
import Tangram exposing (Landing(..), Pulse(..))
import Task


port copyText : String -> Cmd msg


type alias Flags =
    { quoteUrl : String
    , reducedMotion : Bool
    }


type Motion
    = FullMotion
    | ReducedMotion


type CopyId
    = CopyLampElm
    | CopyLampTla
    | CopyMochiTypes
    | CopyMochiTla
    | CopyNpm
    | CopyNix


copySource : CopyId -> String
copySource copyId =
    case copyId of
        CopyLampElm ->
            Snippets.lampElm

        CopyLampTla ->
            Snippets.lampTla

        CopyMochiTypes ->
            Snippets.mochiTypes

        CopyMochiTla ->
            Snippets.mochiTla

        CopyNpm ->
            Snippets.npmQuickStart

        CopyNix ->
            Snippets.nixQuickStart


type alias Model =
    { site : SiteState.Model
    , angles : Tangram.Angles
    , landing : Landing
    , stepGen : Int
    , landGen : Int
    , denyGen : Int
    , copied : Maybe CopyId
    , copyGen : Int
    , motion : Motion
    , mochi : Mochi.Model
    }


type Msg
    = SiteMsg SiteState.Msg
    | AutoStep Int
    | TriggerLand Int
    | EndLand Int
    | ExpireDenied Int
    | Copy CopyId
    | ClearCopied Int
    | SelectTab SetupTab
    | TabFocused
    | MochiMsg Mochi.Msg


main : Program Flags Model Msg
main =
    Browser.element
        { init = init
        , update = update
        , subscriptions = subscriptions
        , view = view
        }


scheduleAutoStep : Motion -> Int -> Cmd Msg
scheduleAutoStep motion gen =
    case motion of
        ReducedMotion ->
            Cmd.none

        FullMotion ->
            Process.sleep 3600 |> Task.perform (\_ -> AutoStep gen)


init : Flags -> ( Model, Cmd Msg )
init flags =
    let
        motion =
            if flags.reducedMotion then
                ReducedMotion

            else
                FullMotion
    in
    ( { site = SiteState.init
      , angles = Tangram.initAngles
      , landing = Settled
      , stepGen = 0
      , landGen = 0
      , denyGen = 0
      , copied = Nothing
      , copyGen = 0
      , motion = motion
      , mochi = Mochi.init flags.quoteUrl
      }
    , scheduleAutoStep motion 0
    )


subscriptions : Model -> Sub Msg
subscriptions model =
    Sub.map MochiMsg (Mochi.subscriptions model.mochi)


update : Msg -> Model -> ( Model, Cmd Msg )
update msg model =
    case msg of
        AutoStep gen ->
            if gen == model.stepGen then
                applySiteMsg SiteState.StepShape model

            else
                ( model, Cmd.none )

        SiteMsg siteMsg ->
            applySiteMsg siteMsg model

        TriggerLand gen ->
            if gen == model.landGen then
                ( { model | landing = Bouncing }
                , Process.sleep 380 |> Task.perform (\_ -> EndLand gen)
                )

            else
                ( model, Cmd.none )

        EndLand gen ->
            if gen == model.landGen then
                ( { model | landing = Settled }, Cmd.none )

            else
                ( model, Cmd.none )

        ExpireDenied gen ->
            if gen == model.denyGen then
                applySiteMsg SiteState.ClearDenied model

            else
                ( model, Cmd.none )

        Copy copyId ->
            let
                gen =
                    model.copyGen + 1
            in
            ( { model | copied = Just copyId, copyGen = gen }
            , Cmd.batch
                [ copyText (copySource copyId)
                , Process.sleep 1400 |> Task.perform (\_ -> ClearCopied gen)
                ]
            )

        ClearCopied gen ->
            if gen == model.copyGen then
                ( { model | copied = Nothing }, Cmd.none )

            else
                ( model, Cmd.none )

        SelectTab tab ->
            let
                ( next, cmd ) =
                    applySiteMsg (chooseTab tab) model
            in
            ( next
            , Cmd.batch [ cmd, Task.attempt (\_ -> TabFocused) (Browser.Dom.focus (tabId tab)) ]
            )

        TabFocused ->
            ( model, Cmd.none )

        MochiMsg mochiMsg ->
            let
                ( nextMochi, mochiCmd ) =
                    Mochi.update mochiMsg model.mochi
            in
            ( { model | mochi = nextMochi }, Cmd.map MochiMsg mochiCmd )


applySiteMsg : SiteState.Msg -> Model -> ( Model, Cmd Msg )
applySiteMsg siteMsg model =
    let
        nextSite =
            SiteState.update siteMsg model.site

        shapeChanged =
            nextSite.shape /= model.site.shape

        nextAngles =
            if shapeChanged then
                Tangram.transitionAngles nextSite.shape model.angles

            else
                model.angles

        nextLanding =
            if shapeChanged then
                Settled

            else
                model.landing

        ( nextLandGen, landCmd ) =
            case model.motion of
                ReducedMotion ->
                    ( model.landGen, Cmd.none )

                FullMotion ->
                    if shapeChanged then
                        let
                            g =
                                model.landGen + 1
                        in
                        ( g, Process.sleep 620 |> Task.perform (\_ -> TriggerLand g) )

                    else
                        ( model.landGen, Cmd.none )

        -- Trying the same forbidden shape again renews the denial even though the state is unchanged.
        denial =
            nextSite.denied /= model.site.denied || (nextSite.denied /= Nothing && nextSite.denied == triedShape siteMsg)

        ( nextDenyGen, denyCmd ) =
            if not denial then
                ( model.denyGen, Cmd.none )

            else
                let
                    g =
                        model.denyGen + 1
                in
                case nextSite.denied of
                    Just _ ->
                        ( g, Process.sleep 1800 |> Task.perform (\_ -> ExpireDenied g) )

                    Nothing ->
                        ( g, Cmd.none )

        ( nextStepGen, autoStepCmd ) =
            if shapeChanged || denial then
                let
                    g =
                        model.stepGen + 1
                in
                ( g, scheduleAutoStep model.motion g )

            else
                ( model.stepGen, Cmd.none )
    in
    ( { model
        | site = nextSite
        , angles = nextAngles
        , landing = nextLanding
        , stepGen = nextStepGen
        , landGen = nextLandGen
        , denyGen = nextDenyGen
      }
    , Cmd.batch [ autoStepCmd, landCmd, denyCmd ]
    )


triedShape : SiteState.Msg -> Maybe Shape
triedShape siteMsg =
    case siteMsg of
        SiteState.TryElm ->
            Just Elm

        SiteState.TryCat ->
            Just Cat

        SiteState.TryHeart ->
            Just Heart

        SiteState.TryFish ->
            Just Fish

        SiteState.StepShape ->
            Nothing

        SiteState.ClearDenied ->
            Nothing

        SiteState.ChooseNpm ->
            Nothing

        SiteState.ChooseNix ->
            Nothing


tryShapeMsg : Shape -> Msg
tryShapeMsg shape =
    SiteMsg
        (case shape of
            Elm ->
                SiteState.TryElm

            Cat ->
                SiteState.TryCat

            Heart ->
                SiteState.TryHeart

            Fish ->
                SiteState.TryFish
        )


view : Model -> Html Msg
view model =
    div []
        [ viewTopbar
        , main_ [ id "top" ]
            [ lazy5 viewHero model.site.shape model.site.denied (denialPulse model.denyGen) model.angles model.landing
            , lazy viewHowItWorks model.copied
            , lazy2 viewMochiSection model.copied model.mochi
            , viewCaseStudies
            , viewTypesSection
            , lazy2 viewQuickStart model.site.setupTab model.copied
            ]
        , viewFooter
        ]


viewTopbar : Html Msg
viewTopbar =
    header [ class "topbar" ]
        [ div [ class "wrap topbar-inner" ]
            [ a [ class "brand", href "#top" ]
                [ Tangram.viewBrandLogo
                , span [ class "brand-name" ] [ text "elm-tla" ]
                ]
            , nav [ class "nav", attribute "aria-label" "Primary" ]
                [ div [ class "nav-links" ]
                    [ a [ href "#how-it-works" ] [ text "How it works" ]
                    , a [ href "#mochi" ] [ text "Live Demo" ]
                    , a [ href "#reports" ] [ text "Case Studies" ]
                    , a [ href "#types" ] [ text "Types" ]
                    , a [ href "#start" ] [ text "Quick Start" ]
                    ]
                , a [ class "nav-gh", href "https://github.com/Arkham/elm-tla" ] [ text "GitHub ↗" ]
                ]
            ]
        ]


{-| Alternates with every denial so a repeated one replays its animation.
-}
denialPulse : Int -> Pulse
denialPulse gen =
    if modBy 2 gen == 0 then
        Ping

    else
        Pong


viewHero : Shape -> Maybe Shape -> Pulse -> Tangram.Angles -> Landing -> Html Msg
viewHero shape denied pulse angles landing =
    div [ class "wrap hero" ]
        [ div [ class "hero-grid" ]
            [ div []
                [ h1 [] [ text "Verify Elm code against a TLA+ model, for free" ]
                , p [ class "hero-lead" ]
                    [ text "elm-tla explores every reachable state of a standard "
                    , a [ href "https://github.com/tlaplus/tlaplus" ] [ text "TLA+" ]
                    , text " specification, then automatically generates and runs an exhaustive elm-test suite against your real Elm code. Leave your Elm code exactly as it is."
                    ]
                , div [ class "hero-actions" ]
                    [ a [ class "btn btn-primary", href "#start" ] [ text "Get Started" ]
                    , a [ class "btn btn-secondary", href "#reports" ] [ text "Read Case Studies" ]
                    ]
                ]
            , Tangram.view
                { shape = shape
                , denied = denied
                , pulse = pulse
                , angles = angles
                , landing = landing
                , onStep = SiteMsg SiteState.StepShape
                , onTry = tryShapeMsg
                }
            ]
        , div [ class "pipeline", attribute "aria-label" "Verification pipeline" ]
            [ pipeStep "01 · Spec" "Write standard TLA+" [ text "Describe your states, transitions, and invariants in a concise TLA+ spec." ]
            , pipeStep "02 · Explore" "Model-check TLA+" [ text "The TLA+ checker computes the exact reachable state graph and labelled transitions." ]
            , pipeStep "03 · Generate" "Decode into Elm types" [ text "elm-tla maps every TLA+ state to your real Elm custom types, records, and imports." ]
            , pipeStep "04 · Verify" "Test every pair" [ text "elm-test checks init plus ", em [] [ text "every" ], text " reachable state against ", em [] [ text "every" ], text " message." ]
            ]
        ]


pipeStep : String -> String -> List (Html msg) -> Html msg
pipeStep num title body =
    div [ class "pipe-step" ]
        [ div [ class "pipe-num" ] [ text num ]
        , h3 [] [ text title ]
        , p [] body
        ]


viewHowItWorks : Maybe CopyId -> Html Msg
viewHowItWorks copied =
    section [ id "how-it-works" ]
        [ div [ class "wrap" ]
            [ div [ class "section-head" ]
                [ p [ class "section-kicker" ] [ text "How it works" ]
                , h2 [] [ text "Why checking every (state, message) pair catches bugs unit tests miss" ]
                , p [ class "section-sub" ]
                    [ text "Elm’s compiler stops runtime crashes, but state-machine bugs still sneak through: a late HTTP response reviving a closed dialog, a timer firing after dismissal, or a double-click duplicating errors. Unit tests only check paths you thought to write. elm-tla tests every reachable state against "
                    , strong [] [ text "every" ]
                    , text " message—including the ones that are supposed to do nothing."
                    ]
                ]
            , div [ class "grid-2" ]
                [ viewCodeCard copied CopyLampElm "examples/lamp/src/Lamp.elm (excerpt)" highlightedLampElm
                , viewCodeCard copied CopyLampTla "examples/lamp/Lamp.tla" highlightedLampTla
                ]
            , div [ class "grid-3" ]
                [ div [ class "card" ]
                    [ h3 [] [ text "No arrow means “must not change”" ]
                    , p [] [ text "In the Lamp spec, SwitchOff is only enabled while Lit. Because no SwitchOff arrow leaves Dark, elm-tla asserts that switching off a dark lamp leaves it Dark." ]
                    ]
                , div [ class "card" ]
                    [ h3 [] [ text "Zero Elm boilerplate" ]
                    , p [] [ text "Your application never imports elm-tla. Write ordinary custom types with payloads, records, Maybe, Result, List, and helper modules—the Elm compiler type-checks every generated test." ]
                    ]
                , div [ class "card" ]
                    [ h3 [] [ text "Standard Elm Architecture by default" ]
                    , p []
                        [ text "Checks Elm’s standard update returning a model and command out of the box, or pass "
                        , code [] [ text "--pure" ]
                        , text " for pure state machines like Mochi."
                        ]
                    ]
                ]
            ]
        ]


viewMochiSection : Maybe CopyId -> Mochi.Model -> Html Msg
viewMochiSection copied mochi =
    section [ id "mochi" ]
        [ div [ class "wrap" ]
            [ div [ class "section-head" ]
                [ p [ class "section-kicker" ] [ text "Interactive Example" ]
                , h2 [] [ text "Meet Mochi — verified by 33 generated tests, running live below" ]
                , p [ class "section-sub" ]
                    [ text "Mochi starts as an egg, hatches after 5 seconds, asks the Elm quote service for a quote when you click "
                    , strong [] [ text "Talk" ]
                    , text ", and ages while waiting. If Mochi starves, a late HTTP reply can never revive it."
                    ]
                ]
            , div [ class "mochi-layout" ]
                [ div [ class "mochi-stage" ]
                    [ Html.map MochiMsg (lazy Mochi.view mochi) ]
                , lazy viewMochiCodeCards copied
                ]
            ]
        ]


viewMochiCodeCards : Maybe CopyId -> Html Msg
viewMochiCodeCards copied =
    div [ class "stack mochi-code" ]
        [ viewCodeCard copied CopyMochiTypes "examples/mochi/src/Pet.elm (types)" highlightedMochiTypes
        , viewCodeCard copied CopyMochiTla "examples/mochi/Mochi.tla" highlightedMochiTla
        ]


viewCaseStudies : Html Msg
viewCaseStudies =
    section [ id "reports" ]
        [ div [ class "wrap" ]
            [ div [ class "section-head" ]
                [ p [ class "section-kicker" ] [ text "Case Studies" ]
                , h2 [] [ text "Real-world Elm projects analyzed with elm-tla" ]
                , p [ class "section-sub" ]
                    [ text "To pressure-test elm-tla’s type system and bug-finding power beyond toy examples, we ran it against four real open-source Elm repositories—checking real modules against small TLA+ specifications." ]
                ]
            , div [ class "stats-strip" ]
                [ statBox "4" "Open-source Elm repositories analyzed"
                , statBox "4" "Real state bugs proven with concrete elm-test counterexamples"
                , statBox "190" "TLA+ states explored (44 distinct) · 206 generated Elm tests"
                ]
            , reportAzimutt
            , reportElmSpa
            , reportEcoCompiler
            , reportEheza
            ]
        ]


statBox : String -> String -> Html msg
statBox val label =
    div [ class "stat" ]
        [ div [ class "stat-value" ] [ text val ]
        , div [ class "stat-label" ] [ text label ]
        ]


reportAzimutt : Html msg
reportAzimutt =
    article [ class "report" ]
        [ div [ class "report-head" ]
            [ div []
                [ h3 [ class "report-title" ]
                    [ text "1. "
                    , a [ href "https://github.com/azimuttapp/azimutt/tree/3f79c2971a8a3be62ccf6003eb17a7ded7640897" ] [ text "Azimutt" ]
                    , text " — Async Timer Race in Toast Notifications"
                    ]
                , p [ class "report-meta" ]
                    [ a [ href "https://github.com/azimuttapp/azimutt/blob/3f79c2971a8a3be62ccf6003eb17a7ded7640897/frontend/src/Services/Toasts.elm#L80-L93" ] [ text "Services/Toasts.elm#L80-L93 ↗" ]
                    , text " · Elm parse: 1.5 ms · 6 TLA+ states · 25 checks (130 ms)"
                    ]
                ]
            , span [ class "badge badge-bug" ] [ text "Bug Proven · 1 Counterexample" ]
            ]
        , p [] [ text "Azimutt’s toast service manages a queue of notification records spanning four modules. Adding a toast inserts it closed and schedules a 1 ms show timer for its enter animation. Clicking dismiss closes it and schedules removal 300 ms later." ]
        , div [ class "callout callout-bug" ]
            [ strong [] [ text "Bug found: " ]
            , text "If the user dismisses the toast before the 1 ms show timer arrives, the update function handles the late show message unconditionally and flips the toast back open—re-opening a dismissed notification and scheduling a duplicate hide timer before removal abruptly yanks it from the DOM."
            ]
        , termCard "elm-tla check counterexample (24 passed, 1 failed)"
            [ span [ class "term-dim" ] [ text "↓ ToastsBugCheck against TLA+\n↓ from { inner = { index = 1, toasts = [ { key = \"0\", ..., isOpen = False } ] }, dismissed = True }\n" ]
            , span [ class "term-err" ] [ text "✗ Show0\n\n" ]
            , text "    { dismissed = True, inner = { index = 1, toasts = [{ ..., "
            , span [ class "term-err" ] [ text "isOpen = True" ]
            , text ", key = \"0\" }] } }\n    ╷\n    │ Expect.equal\n    ╵\n    { dismissed = True, inner = { index = 1, toasts = [{ ..., "
            , span [ class "term-ok" ] [ text "isOpen = False" ]
            , text ", key = \"0\" }] } }"
            ]
        , div [ class "callout callout-fix" ]
            [ strong [] [ text "How to fix it: " ]
            , text "Replace the open boolean with a 3-state custom type (Entering, Visible, Leaving), and only let the show timer transition Entering to Visible so a Leaving toast ignores late show events."
            ]
        ]


reportElmSpa : Html msg
reportElmSpa =
    article [ class "report" ]
        [ div [ class "report-head" ]
            [ div []
                [ h3 [ class "report-title" ]
                    [ text "2. "
                    , a [ href "https://github.com/rtfeldman/elm-spa-example/tree/cb32acd73c3d346d0064e7923049867d8ce67193" ] [ text "elm-spa-example" ]
                    , text " — Duplicate & Stale Login Errors"
                    ]
                , p [ class "report-meta" ]
                    [ a [ href "https://github.com/rtfeldman/elm-spa-example/blob/cb32acd73c3d346d0064e7923049867d8ce67193/src/Page/Login.elm#L180-L188" ] [ text "Page/Login.elm#L180-L188 ↗" ]
                    , text " · Elm parse: 0.2 ms · 18 TLA+ states · 91 checks (174 ms)"
                    ]
                ]
            , span [ class "badge badge-bug" ] [ text "Bug Proven · 14 Counterexamples" ]
            ]
        , p [] [ text "In the canonical Elm RealWorld SPA, the login page validates the form on submit and sends an HTTP login request. Because the model doesn’t track an in-flight submission and appends server failures onto existing errors instead of replacing them, two subtle bugs slip through." ]
        , div [ class "callout callout-bug" ]
            [ strong [] [ text "Bugs found: " ]
            , text "(1) Double-clicking Submit (or retrying while a prior request fails) duplicates the same server error in the error list. (2) Triggering a blank-field validation error while a previous login request is still in flight leaves stale client validation errors stacked next to the late server error."
            ]
        , termCard "elm-tla check counterexamples (77 passed, 14 failed)"
            [ span [ class "term-dim" ] [ text "↓ from { problems = [ ServerError \"Server error\" ], form = { email = \"a@b.com\", password = \"secret\" } }\n" ]
            , span [ class "term-err" ] [ text "✗ ServerFail\n" ]
            , text "    problems = ["
            , span [ class "term-err" ] [ text "ServerError \"Server error\", ServerError \"Server error\"" ]
            , text "]\n    ╷\n    │ Expect.equal\n    ╵\n    problems = ["
            , span [ class "term-ok" ] [ text "ServerError \"Server error\"" ]
            , text "]\n\n"
            , span [ class "term-dim" ] [ text "↓ from { problems = [ InvalidEntry Email \"email can't be blank.\" ], form = { email = \"\", password = \"secret\" } }\n" ]
            , span [ class "term-err" ] [ text "✗ ServerFail\n" ]
            , text "    problems = ["
            , span [ class "term-err" ] [ text "InvalidEntry Email \"email can't be blank.\", ServerError \"Server error\"" ]
            , text "]\n    ╷\n    │ Expect.equal\n    ╵\n    problems = ["
            , span [ class "term-ok" ] [ text "ServerError \"Server error\"" ]
            , text "]"
            ]
        , div [ class "callout callout-fix" ]
            [ strong [] [ text "How to fix it: " ]
            , text "Replace the existing error list with the incoming server errors instead of appending, and guard against duplicate submissions with an explicit in-flight state."
            ]
        ]


reportEcoCompiler : Html msg
reportEcoCompiler =
    article [ class "report" ]
        [ div [ class "report-head" ]
            [ div []
                [ h3 [ class "report-title" ]
                    [ text "3. "
                    , a [ href "https://github.com/eco-lang/eco-compiler/tree/9b2e312f098a7bc44c27760feb51452e0381b554" ] [ text "eco-compiler" ]
                    , text " — Out-of-Capacity Ghost Bits in Data.BitSet"
                    ]
                , p [ class "report-meta" ]
                    [ a [ href "https://github.com/eco-lang/eco-compiler/blob/9b2e312f098a7bc44c27760feb51452e0381b554/compiler/src/Data/BitSet.elm#L304-L310" ] [ text "Data/BitSet.elm#L304-L310 ↗" ]
                    , text " · Elm parse: 0.1 ms · 12 TLA+ states · 49 checks (100 ms)"
                    ]
                ]
            , span [ class "badge badge-bug" ] [ text "Bug Proven · 4 Counterexamples" ]
            ]
        , p [] [ text "eco-compiler is an Elm compiler written in Elm (300+ compiler modules). Its dense integer bitset packs 32 bits per word alongside a capacity limit. Membership checks and normal inserts clamp to the capacity, while bulk word writes replace a full 32-bit word directly and growing inserts expand the capacity to the next multiple of 64." ]
        , div [ class "callout callout-bug" ]
            [ strong [] [ text "Bug found: " ]
            , text "Writing three set bits (value 7) into word 0 of a capacity-2 bitset leaves bit 2 stored unmasked. That breaks the count invariant immediately—count reports 3 while membership checks say bit 2 is absent—and if a later growing insert expands the capacity to 64 without clearing stale bits, bit 2 silently flips from absent to present even though it was never inserted."
            ]
        , termCard "elm-tla check --pure counterexample (45 passed, 4 failed)"
            [ span [ class "term-dim" ] [ text "↓ BitSetCheck against TLA+\n↓ from { size = 2, word0 = 0, has0 = False, has1 = False, has2 = False, has3 = False, count = 0 }\n" ]
            , span [ class "term-err" ] [ text "✗ SetWordLow3Bits\n\n" ]
            , text "    { "
            , span [ class "term-err" ] [ text "count = 3" ]
            , text ", has0 = True, has1 = True, has2 = False, has3 = False, size = 2, "
            , span [ class "term-err" ] [ text "word0 = 7" ]
            , text " }\n    ╷\n    │ Expect.equal\n    ╵\n    { "
            , span [ class "term-ok" ] [ text "count = 2" ]
            , text ", has0 = True, has1 = True, has2 = False, has3 = False, size = 2, "
            , span [ class "term-ok" ] [ text "word0 = 3" ]
            , text " }"
            ]
        , div [ class "callout callout-fix" ]
            [ strong [] [ text "How to fix it: " ]
            , text "Mask bulk word writes to the valid bits below the bitset’s capacity whenever writing the final partial word, preserving the count invariant and preventing ghost-bit resurrection when the set grows."
            ]
        ]


reportEheza : Html msg
reportEheza =
    article [ class "report" ]
        [ div [ class "report-head" ]
            [ div []
                [ h3 [ class "report-title" ]
                    [ text "4. "
                    , a [ href "https://github.com/TIP-Global-Health/eheza-app/tree/f851e440dc5ee450b2c42ecaa59cfca75522c45e" ] [ text "E-Heza" ]
                    , text " — Stuck Photo Sync Lane When Downloads Are Disabled"
                    ]
                , p [ class "report-meta" ]
                    [ a [ href "https://github.com/TIP-Global-Health/eheza-app/blob/f851e440dc5ee450b2c42ecaa59cfca75522c45e/client/src/elm/SyncManager/Utils.elm#L387-L413" ] [ text "SyncManager/Utils.elm#L387-L413 ↗" ]
                    , text " · "
                    , a [ href "https://github.com/TIP-Global-Health/eheza-app/blob/f851e440dc5ee450b2c42ecaa59cfca75522c45e/client/src/elm/SyncManager/Update.elm#L637-L660" ] [ text "Update.elm#L637-L660 ↗" ]
                    , text " · Elm parse: 0.2 ms · 8 TLA+ states · 41 checks (322 ms)"
                    ]
                ]
            , span [ class "badge badge-bug" ] [ text "Bug Proven · 1 Counterexample" ]
            ]
        , p [] [ text "E-Heza is a large offline-first electronic medical record app used in health clinics. Its sync manager runs a background photo-download lane alongside data sync, with a mode to disable photo downloads entirely. While the lane is idle, a periodic timer decides whether to start the next photo batch." ]
        , div [ class "callout callout-bug" ]
            [ strong [] [ text "Bug found: " ]
            , text "When photo downloads are disabled, the first timer tick still moves the lane from idle into an “in-progress (none)” state. Once there, both deferred-photo fetch handlers do nothing and never rotate back to idle—trapping the lane in-progress and permanently switching its subscription timer from the slow idle interval to the fast active sync rate."
            ]
        , termCard "elm-tla check --pure counterexample (40 passed, 1 failed)"
            [ span [ class "term-dim" ] [ text "↓ SyncPhotosCheck against TLA+\n↓ from { mode = None, status = Idle, cycle = SyncCycleOn }\n" ]
            , span [ class "term-err" ] [ text "✗ FetchPhotos\n\n" ]
            , text "    { cycle = SyncCycleOn, mode = None, "
            , span [ class "term-err" ] [ text "status = InProcessNone" ]
            , text " }\n    ╷\n    │ Expect.equal\n    ╵\n    { cycle = SyncCycleOn, mode = None, "
            , span [ class "term-ok" ] [ text "status = Idle" ]
            , text " }"
            ]
        , div [ class "callout callout-fix" ]
            [ strong [] [ text "How to fix it: " ]
            , text "Keep the photo lane idle when downloads are disabled—or remove the disabled mode from the in-progress state altogether so an “in-progress disabled” state is impossible to represent."
            ]
        ]


termCard : String -> List (Html msg) -> Html msg
termCard title content =
    div [ class "code-card" ]
        [ div [ class "code-header" ] [ span [] [ text title ] ]
        , pre [] [ code [] content ]
        ]


viewTypesSection : Html Msg
viewTypesSection =
    section [ id "types" ]
        [ div [ class "wrap" ]
            [ div [ class "section-head" ]
                [ p [ class "section-kicker" ] [ text "Idiomatic Elm Types" ]
                , h2 [] [ text "Works with real Elm types" ]
                , p [ class "section-sub" ]
                    [ text "Model your domain with real Elm types—custom types with payloads, record models, multi-variable TLA+ specs, and imported local modules." ]
                ]
            , div [ class "table-wrap" ]
                [ table []
                    [ thead []
                        [ tr []
                            [ th [] [ text "Elm Type" ]
                            , th [] [ text "TLA+ Representation" ]
                            , th [] [ text "Example" ]
                            ]
                        ]
                    , tbody []
                        [ typeRow [ text "Nullary constructor (", code [] [ text "Dark" ], text ", ", code [] [ text "Egg" ], text ")" ]
                            [ code [] [ text "\"Dark\"" ], text " or ", code [] [ text "<<\"Egg\">>" ] ]
                            [ code [] [ text "state = \"Dark\"" ] ]
                        , typeRow [ text "ADT with payloads (", code [] [ text "Alive Hunger Speech" ], text ")" ]
                            [ code [] [ text "<<\"Alive\", \"Full\", \"Quiet\">>" ] ]
                            [ code [] [ text "state = <<\"Alive\", \"Full\", \"Quiet\">>" ] ]
                        , typeRow [ code [] [ text "Bool" ] ]
                            [ code [] [ text "TRUE" ], text " / ", code [] [ text "FALSE" ] ]
                            [ code [] [ text "thinking = FALSE" ] ]
                        , typeRow [ code [] [ text "Int" ], text " / ", code [] [ text "Float" ] ]
                            [ text "Integer (", code [] [ text "0" ], text ", ", code [] [ text "42" ], text ", ", code [] [ text "-1" ], text ")" ]
                            [ code [] [ text "count = 3" ] ]
                        , typeRow [ code [] [ text "String" ] ]
                            [ text "String literal" ]
                            [ code [] [ text "query = \"sol\"" ] ]
                        , typeRow [ code [] [ text "Maybe a" ] ]
                            [ code [] [ text "\"Nothing\"" ], text " / ", code [] [ text "<<\"Nothing\">>" ], text " / ", code [] [ text "<<\"Just\", x>>" ] ]
                            [ code [] [ text "<<\"Just\", \"Full\">>" ] ]
                        , typeRow [ code [] [ text "Result e a" ] ]
                            [ code [] [ text "<<\"Ok\", x>>" ], text " / ", code [] [ text "<<\"Err\", e>>" ] ]
                            [ code [] [ text "<<\"Err\", \"offline\">>" ] ]
                        , typeRow [ code [] [ text "List a" ] ]
                            [ text "Sequence ", code [] [ text "<<x, y>>" ] ]
                            [ code [] [ text "<<\"a\", \"b\">>" ] ]
                        , typeRow [ text "Tuple ", code [] [ text "( a, b )" ], text " & Unit ", code [] [ text "()" ] ]
                            [ code [] [ text "<<x, y>>" ], text " / ", code [] [ text "<<>>" ] ]
                            [ code [] [ text "<<1, TRUE>>" ] ]
                        , typeRow [ text "Record ", code [] [ text "{ a : A, b : B }" ] ]
                            [ code [] [ text "[a |-> x, b |-> y]" ], text " or ", code [] [ text "VARIABLES a, b" ] ]
                            [ code [] [ text "[hunger |-> \"Full\", open |-> TRUE]" ] ]
                        ]
                    ]
                ]
            ]
        ]


typeRow : List (Html msg) -> List (Html msg) -> List (Html msg) -> Html msg
typeRow c1 c2 c3 =
    tr []
        [ td [] c1
        , td [ attribute "data-label" "TLA+" ] c2
        , td [ attribute "data-label" "Example" ] c3
        ]


viewQuickStart : SetupTab -> Maybe CopyId -> Html Msg
viewQuickStart setupTab copied =
    section [ id "start" ]
        [ div [ class "wrap" ]
            [ div [ class "section-head" ]
                [ p [ class "section-kicker" ] [ text "Quick Start" ]
                , h2 [] [ text "Run it with npm or Nix Flakes" ]
                , p [ class "section-sub" ]
                    [ text ("Pick whichever workflow fits your machine—both pin Elm " ++ Snippets.elmVersion ++ ", elm-test, and the ")
                    , a [ href "https://github.com/tlaplus/tlaplus" ] [ text "TLA+" ]
                    , text " model checker."
                    ]
                ]
            , div [ class "tabs", attribute "role" "tablist", attribute "aria-label" "Setup options" ]
                [ tabButton setupTab Npm "npm + Rust"
                , tabButton setupTab Nix "Nix Flakes"
                ]
            , tabPanel setupTab Npm (viewCodeCard copied CopyNpm "Requires Node.js 20+ and Rust" [ text Snippets.npmQuickStart ])
            , tabPanel setupTab Nix (viewCodeCard copied CopyNix "Requires Nix with flakes enabled" [ text Snippets.nixQuickStart ])
            , div [ class "callout callout-fix" ]
                [ strong [] [ text "Want faster TLA+ checking? " ]
                , text "Under the hood, both setups ship with "
                , a [ href "https://github.com/mattzcarey/everystate" ] [ text "EveryState" ]
                , text "—a faster, TLC-compatible implementation of "
                , a [ href "https://github.com/tlaplus/tlaplus" ] [ text "tlaplus/tlaplus" ]
                , text " that runs without a JVM. You can use EveryState directly on any standard TLA+ spec too."
                ]
            ]
        ]


tabId : SetupTab -> String
tabId tab =
    case tab of
        Npm ->
            "tab-npm"

        Nix ->
            "tab-nix"


panelId : SetupTab -> String
panelId tab =
    case tab of
        Npm ->
            "panel-npm"

        Nix ->
            "panel-nix"


chooseTab : SetupTab -> SiteState.Msg
chooseTab tab =
    case tab of
        Npm ->
            SiteState.ChooseNpm

        Nix ->
            SiteState.ChooseNix


otherTab : SetupTab -> SetupTab
otherTab tab =
    case tab of
        Npm ->
            Nix

        Nix ->
            Npm


{-| WAI-ARIA tabs: only the active tab is in the Tab order, and arrow keys move between tabs.
-}
tabButton : SetupTab -> SetupTab -> String -> Html Msg
tabButton activeTab tab label =
    let
        ( selected, index ) =
            if activeTab == tab then
                ( "true", 0 )

            else
                ( "false", -1 )
    in
    button
        [ class "tab"
        , id (tabId tab)
        , type_ "button"
        , attribute "role" "tab"
        , attribute "aria-controls" (panelId tab)
        , attribute "aria-selected" selected
        , tabindex index
        , onClick (SiteMsg (chooseTab tab))
        , preventDefaultOn "keydown" (Decode.andThen (tabKey tab) (Decode.field "key" Decode.string))
        ]
        [ text label ]


tabKey : SetupTab -> String -> Decode.Decoder ( Msg, Bool )
tabKey tab key =
    case key of
        "ArrowLeft" ->
            Decode.succeed ( SelectTab (otherTab tab), True )

        "ArrowRight" ->
            Decode.succeed ( SelectTab (otherTab tab), True )

        "Home" ->
            Decode.succeed ( SelectTab Npm, True )

        "End" ->
            Decode.succeed ( SelectTab Nix, True )

        _ ->
            Decode.fail "not a tab navigation key"


{-| Every panel stays in the DOM so each tab's aria-controls points at a real element.
-}
tabPanel : SetupTab -> SetupTab -> Html Msg -> Html Msg
tabPanel activeTab tab content =
    div
        [ id (panelId tab)
        , attribute "role" "tabpanel"
        , attribute "aria-labelledby" (tabId tab)
        , hidden (activeTab /= tab)
        ]
        [ content ]


highlightedLampElm : List (Html Msg)
highlightedLampElm =
    Highlight.highlight ElmLang Snippets.lampElm


highlightedLampTla : List (Html Msg)
highlightedLampTla =
    Highlight.highlight TlaLang Snippets.lampTla


highlightedMochiTypes : List (Html Msg)
highlightedMochiTypes =
    Highlight.highlight ElmLang Snippets.mochiTypes


highlightedMochiTla : List (Html Msg)
highlightedMochiTla =
    Highlight.highlight TlaLang Snippets.mochiTla


viewCodeCard : Maybe CopyId -> CopyId -> String -> List (Html Msg) -> Html Msg
viewCodeCard copied copyId title rendered =
    let
        btnLabel =
            if copied == Just copyId then
                "Copied"

            else
                "Copy"
    in
    div [ class "code-card" ]
        [ div [ class "code-header" ]
            [ span [] [ text title ]
            , button [ class "copy-btn", type_ "button", onClick (Copy copyId) ] [ text btnLabel ]
            ]
        , pre [] [ code [] rendered ]
        ]


viewFooter : Html Msg
viewFooter =
    footer []
        [ div [ class "wrap footer-inner" ]
            [ span []
                [ text "elm-tla · MIT License · "
                , text "This site is written in Elm and verified with elm-tla ("
                , a [ href "https://github.com/Arkham/elm-tla/blob/main/site/Site.tla" ] [ text "Site.tla" ]
                , text " · "
                , a [ href "https://github.com/Arkham/elm-tla/blob/main/site/src/SiteState.elm" ] [ text "SiteState.elm" ]
                , text ")"
                ]
            , span []
                [ text "Powered by "
                , a [ href "https://elm-lang.org/" ] [ text "Elm" ]
                , text " and "
                , a [ href "https://github.com/tlaplus/tlaplus" ] [ text "TLA+" ]
                , text "."
                ]
            ]
        ]
