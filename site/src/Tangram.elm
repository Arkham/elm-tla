module Tangram exposing (Angles, Landing(..), Pulse(..), initAngles, transitionAngles, view, viewBrandLogo)

import Html exposing (Html, button, div, figcaption, figure)
import Html.Attributes
import Html.Events
import SiteState exposing (Shape(..))
import Svg exposing (Svg, defs, g, marker, path, polygon, svg)
import Svg.Attributes as SA


type alias Angles =
    { bigA : Int
    , bigB : Int
    , med : Int
    , para : Int
    , smallA : Int
    , sq : Int
    , smallB : Int
    }


type alias Pose =
    { bigA : ( Int, Int, Int )
    , bigB : ( Int, Int, Int )
    , med : ( Int, Int, Int )
    , para : ( Int, Int, Int )
    , smallA : ( Int, Int, Int )
    , sq : ( Int, Int, Int )
    , smallB : ( Int, Int, Int )
    }


poseOf : Shape -> Pose
poseOf shape =
    case shape of
        Elm ->
            { bigA = ( 100, 95, 0 )
            , bigB = ( 100, 295, -90 )
            , med = ( 200, 95, 0 )
            , para = ( 100, 95, 0 )
            , smallA = ( 150, 145, 0 )
            , sq = ( 200, 195, 0 )
            , smallB = ( 300, 195, 90 )
            }

        Cat ->
            { sq = ( 65, 115, 0 )
            , smallA = ( 65, 115, -90 )
            , smallB = ( 165, 15, 90 )
            , bigA = ( 115, 165, 0 )
            , bigB = ( 115, 365, -90 )
            , med = ( 215, 265, 0 )
            , para = ( 315, 365, -90 )
            }

        Heart ->
            { bigA = ( 50, 200, -90 )
            , bigB = ( 250, 100, 0 )
            , med = ( 150, 200, 0 )
            , sq = ( 150, 300, 0 )
            , para = ( 50, 200, 0 )
            , smallA = ( 100, 250, 0 )
            , smallB = ( 250, 100, 90 )
            }

        Fish ->
            { bigA = ( 150, 205, -90 )
            , bigB = ( 350, 205, 90 )
            , sq = ( 50, 205, 0 )
            , smallA = ( 50, 205, -90 )
            , smallB = ( 50, 305, -90 )
            , para = ( 200, 55, 90 )
            , med = ( 250, 305, 180 )
            }


initAngles : Angles
initAngles =
    let
        p =
            poseOf Elm
    in
    { bigA = third p.bigA
    , bigB = third p.bigB
    , med = third p.med
    , para = third p.para
    , smallA = third p.smallA
    , sq = third p.sq
    , smallB = third p.smallB
    }


transitionAngles : Shape -> Angles -> Angles
transitionAngles shape current =
    let
        p =
            poseOf shape
    in
    { bigA = shortestAngle current.bigA (third p.bigA)
    , bigB = shortestAngle current.bigB (third p.bigB)
    , med = shortestAngle current.med (third p.med)
    , para = shortestAngle current.para (third p.para)
    , smallA = shortestAngle current.smallA (third p.smallA)
    , sq = shortestAngle current.sq (third p.sq)
    , smallB = shortestAngle current.smallB (third p.smallB)
    }


shortestAngle : Int -> Int -> Int
shortestAngle from target =
    let
        raw =
            modBy 360 (target - from + 540) - 180

        delta =
            if raw == -180 then
                180

            else
                raw
    in
    from + delta


third : ( a, b, c ) -> c
third ( _, _, c ) =
    c


viewBrandLogo : Svg msg
viewBrandLogo =
    svg [ SA.class "brand-tangram", SA.viewBox "0 0 100 100", Html.Attributes.attribute "aria-hidden" "true" ]
        [ g [ SA.stroke "#f6f3ea", SA.strokeWidth "4", SA.strokeLinejoin "round" ]
            [ polygon [ SA.points "0,0 50,50 0,100", SA.fill "#193129" ] []
            , polygon [ SA.points "0,100 50,50 100,100", SA.fill "#2f7a63" ] []
            , polygon [ SA.points "50,0 100,0 100,50", SA.fill "#d99b26" ] []
            , polygon [ SA.points "0,0 50,0 75,25 25,25", SA.fill "#689f8b" ] []
            , polygon [ SA.points "25,25 75,25 50,50", SA.fill "#c85d3d" ] []
            , polygon [ SA.points "50,50 75,25 100,50 75,75", SA.fill "#245c4b" ] []
            , polygon [ SA.points "75,75 100,50 100,100", SA.fill "#e5ba5c" ] []
            ]
        ]


type Landing
    = Settled
    | Bouncing


{-| CSS only restarts an animation when its name changes, so denials alternate between two.
-}
type Pulse
    = Ping
    | Pong


type alias Config msg =
    { shape : Shape
    , denied : Maybe Shape
    , pulse : Pulse
    , angles : Angles
    , landing : Landing
    , onStep : msg
    , onTry : Shape -> msg
    }


view : Config msg -> Html msg
view config =
    let
        pose =
            poseOf config.shape

        stageClass =
            case config.landing of
                Bouncing ->
                    "tangram-stage is-landing"

                Settled ->
                    "tangram-stage"

        -- Only denials are announced; the caption also changes on every auto-step.
        ( captionClass, announcement, caption ) =
            case config.denied of
                Just bad ->
                    ( "cycle-caption is-denied"
                    , SiteState.shapeName config.shape
                        ++ " → "
                        ++ SiteState.shapeName bad
                        ++ " not allowed — must go to "
                        ++ SiteState.shapeName (SiteState.nextShape config.shape)
                    , ""
                    )

                Nothing ->
                    ( "cycle-caption"
                    , ""
                    , "next transition: "
                        ++ SiteState.shapeName config.shape
                        ++ " → "
                        ++ SiteState.shapeName (SiteState.nextShape config.shape)
                    )
    in
    figure [ Html.Attributes.class "hero-art" ]
        [ div [ Html.Attributes.class "hero-art-pair" ]
            [ button
                [ Html.Attributes.type_ "button"
                , Html.Attributes.class "tangram-btn"
                , Html.Attributes.attribute "aria-label"
                    ("Elm tangram showing " ++ SiteState.shapeName config.shape ++ ". Activate to advance.")
                , Html.Events.onClick config.onStep
                ]
                [ svg
                    [ SA.class stageClass
                    , SA.viewBox "0 0 400 390"
                    , Html.Attributes.attribute "aria-hidden" "true"
                    ]
                    [ g [ SA.stroke "#f6f3ea", SA.strokeWidth "4.5", SA.strokeLinejoin "round" ]
                        [ piece "0,0 100,100 0,200" "#193129" pose.bigA config.angles.bigA
                        , piece "0,0 100,100 0,200" "#2f7a63" pose.bigB config.angles.bigB
                        , piece "0,0 100,0 100,100" "#d99b26" pose.med config.angles.med
                        , piece "0,0 100,0 150,50 50,50" "#689f8b" pose.para config.angles.para
                        , piece "0,0 100,0 50,50" "#c85d3d" pose.smallA config.angles.smallA
                        , piece "0,0 50,-50 100,0 50,50" "#245c4b" pose.sq config.angles.sq
                        , piece "0,0 100,0 50,50" "#e5ba5c" pose.smallB config.angles.smallB
                        ]
                    ]
                ]
            , viewCycleGraph config.shape config.denied config.pulse config.onTry
            ]
        , figcaption [ Html.Attributes.class captionClass ]
            [ Html.span [ Html.Attributes.attribute "aria-live" "polite" ] [ Html.text announcement ]
            , Html.text caption
            ]
        ]


piece : String -> String -> ( Int, Int, Int ) -> Int -> Svg msg
piece pts fill ( tx, ty, _ ) deg =
    polygon
        [ SA.class "tangram-piece"
        , SA.points pts
        , SA.fill fill
        , Html.Attributes.style "transform"
            ("translate(" ++ String.fromInt tx ++ "px, " ++ String.fromInt ty ++ "px) rotate(" ++ String.fromInt deg ++ "deg)")
        ]
        []


viewCycleGraph : Shape -> Maybe Shape -> Pulse -> (Shape -> msg) -> Html msg
viewCycleGraph currentShape denied pulse onTry =
    let
        arcFor s dStr =
            let
                active =
                    currentShape == s
            in
            path
                [ SA.class
                    (if active then
                        "cycle-arc is-next"

                     else
                        "cycle-arc"
                    )
                , SA.d dStr
                , SA.markerEnd
                    (if active then
                        "url(#cycle-arrow-active)"

                     else
                        "url(#cycle-arrow)"
                    )
                ]
                []

        nodeBtn s posClass label =
            let
                stateClass =
                    if currentShape == s then
                        " is-active"

                    else if denied == Just s then
                        case pulse of
                            Ping ->
                                " is-denied"

                            Pong ->
                                " is-denied is-denied-again"

                    else if SiteState.nextShape currentShape == s then
                        " is-next"

                    else
                        ""
            in
            button
                [ Html.Attributes.type_ "button"
                , Html.Attributes.class ("cycle-btn " ++ posClass ++ stateClass)
                , Html.Attributes.attribute "aria-pressed"
                    (if currentShape == s then
                        "true"

                     else
                        "false"
                    )
                , Html.Events.onClick (onTry s)
                ]
                [ Html.text label ]
    in
    div [ Html.Attributes.class "cycle-wrap", Html.Attributes.attribute "role" "group", Html.Attributes.attribute "aria-label" "Tangram state cycle: Elm, Cat, Heart, Fish" ]
        [ svg
            [ SA.class "cycle-graph"
            , SA.viewBox "0 0 220 220"
            , Html.Attributes.attribute "aria-hidden" "true"
            ]
            [ defs []
                [ marker [ SA.id "cycle-arrow", SA.viewBox "0 0 10 10", SA.refX "8", SA.refY "5", SA.markerWidth "5.5", SA.markerHeight "5.5", SA.orient "auto" ]
                    [ path [ SA.d "M 0 1 L 10 5 L 0 9 z", SA.fill "#b7afa0" ] [] ]
                , marker [ SA.id "cycle-arrow-active", SA.viewBox "0 0 10 10", SA.refX "8", SA.refY "5", SA.markerWidth "6", SA.markerHeight "6", SA.orient "auto" ]
                    [ path [ SA.d "M 0 1 L 10 5 L 0 9 z", SA.fill "#2f7a63" ] [] ]
                ]
            , arcFor Elm "M 142 36 A 76 76 0 0 1 184 90"
            , arcFor Cat "M 184 130 A 76 76 0 0 1 142 184"
            , arcFor Heart "M 78 184 A 76 76 0 0 1 36 130"
            , arcFor Fish "M 36 90 A 76 76 0 0 1 78 36"
            ]
        , nodeBtn Elm "pos-top" "Elm"
        , nodeBtn Cat "pos-right" "Cat"
        , nodeBtn Heart "pos-bottom" "Heart"
        , nodeBtn Fish "pos-left" "Fish"
        ]
